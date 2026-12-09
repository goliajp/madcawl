//! `madcawl-shell render`: a page, given as HTML on stdin or in a file, laid out at a width and painted
//! whole, as tall as its content, then trimmed to what differs from the page's background with a margin
//! of [`MARGIN`] CSS px kept around it. It writes `<prefix>.png`, `<prefix>.webp` (lossless) and
//! `<prefix>.json`: the trimmed size, whether the page was cut at the bitmap's limit, each stage's time,
//! and the box of every `a` and `img` element, one per line fragment, in CSS px of the trimmed page.
//!
//! Nothing is fetched. An image is drawn from a `data:` URL, from the file a `--resource <url>=<file>`
//! maps its exact URL to (the URL is everything before the last `=`), or for a file's page from the
//! local file beside it its URL names; only a file's page reads stylesheets, the local files beside it its
//! `<link>`s name. A page from stdin reads no file but its `--resource` files and the fonts. Run as a subprocess it can limit its own
//! memory and CPU time ([`crate::limits`]); reaching a limit exits with a fixed code and leaves no output
//! file. The files are written under temporary names and renamed only once all three are complete,
//! `.json` last: a caller takes the `.json` as the sign that the set is whole, and removes any `*.tmp` a
//! process killed outright (the CPU limit's hard backstop) leaves behind. Boxes are not clipped to the
//! trimmed bitmap, and a page cut at the bitmap's limit keeps a margin below the cut.

mod boxes;
mod json;

use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use madcawl_html::Encoding;
use madcawl_layout::Layout;
use madcawl_paint::trim::trim;
use madcawl_paint::{RectF, Rgba, encode_webp, raster};

use crate::faces::Faces;
use crate::load::{self, MAX_FILE, Sheets};
use crate::{images, limits, rusage, shot};

pub use boxes::{ElementBox, element_boxes};
pub use json::{Report, json};

pub const USAGE: &str =
    "madcawl-shell render <file|-> -o <prefix> [--width <css px, 320-1600>] [--scale 1|2]
           [--charset <label>] [--max-mem <MiB>] [--max-cpu <seconds>] [--resource <url>=<file>]...
         writes <prefix>.png, .webp and .json; exits 3 at the memory limit, 4 at the CPU limit
       ";

/// The margin of background kept around a trimmed page, in CSS px.
pub const MARGIN: f32 = 8.0;
/// The viewport height a page is laid out in, for what depends on it (`vh`, a root of `height: 100%`);
/// the page is painted as tall as its content, whatever this is.
pub const LAYOUT_HEIGHT: f32 = 800.0;

#[derive(Clone, Debug)]
pub struct Options {
    pub path: String,
    pub out: String,
    pub width: f32,
    pub scale: f32,
    pub charset: Option<Encoding>,
    /// MiB
    pub max_mem: Option<usize>,
    pub max_cpu: Option<u64>,
    pub faces: Faces,
    /// The files images of these exact URLs are read from
    pub resources: Vec<(String, PathBuf)>,
}

pub fn parse_args(args: &[&str]) -> Option<Options> {
    let [path, rest @ ..] = args else {
        return None;
    };
    let mut o = Options {
        path: (*path).to_owned(),
        out: String::new(),
        width: 800.0,
        scale: 2.0,
        charset: None,
        max_mem: None,
        max_cpu: None,
        faces: Faces::default(),
        resources: Vec::new(),
    };
    let mut rest = rest.iter();
    while let Some(&opt) = rest.next() {
        let v = *rest.next()?;
        match opt {
            "-o" if !v.is_empty() => o.out = v.to_owned(),
            "--width" => {
                o.width = v.parse::<u16>().ok().filter(|w| (320..=1600).contains(w))? as f32
            }
            "--scale" if matches!(v, "1" | "2") => o.scale = v.parse().ok()?,
            "--charset" => o.charset = Some(Encoding::for_label(v.as_bytes())?),
            "--max-mem" => o.max_mem = Some(v.parse().ok().filter(|m| (1..=1 << 20).contains(m))?),
            "--max-cpu" => o.max_cpu = Some(v.parse().ok().filter(|s| (1..=86_400).contains(s))?),
            "--resource" => {
                let (url, file) = v
                    .rsplit_once('=')
                    .filter(|(u, f)| !u.is_empty() && !f.is_empty())?;
                o.resources.push((url.to_owned(), PathBuf::from(file)));
            }
            _ if o.faces.option(opt, v) => {}
            _ => return None,
        }
    }
    (!o.out.is_empty() && o.faces.complete()).then_some(o)
}

/// The three files a render writes.
pub struct Rendered {
    pub png: Vec<u8>,
    pub webp: Vec<u8>,
    pub json: String,
    pub report: Report,
}

fn timed<R>(
    times: &mut Vec<(&'static str, Duration)>,
    name: &'static str,
    f: impl FnOnce() -> R,
) -> R {
    let t = Instant::now();
    let r = f();
    times.push((name, t.elapsed()));
    r
}

// the canvas colour as the raster stores it, premultiplied BGRA
fn premultiplied(c: Rgba) -> [u8; 4] {
    let [r, g, b, a] = c.0;
    let p = |v: u8| ((v as u32 * a as u32 + 127) / 255) as u8;
    [p(b), p(g), p(r), a]
}

/// Renders `bytes`, a page whose stylesheets are read from beside `base` when it is given; `times` holds
/// the stages already timed, such as reading the input.
pub fn render(
    bytes: &[u8],
    base: Option<&Path>,
    o: &Options,
    mut times: Vec<(&'static str, Duration)>,
) -> io::Result<Rendered> {
    let fonts = o.faces.load()?;
    let cpu = rusage::cpu_time();
    let (dom, encoding) = timed(&mut times, "parse", || load::parse(bytes, o.charset));
    let device = madcawl_css::style::Device {
        width: o.width as f64,
        height: LAYOUT_HEIGHT as f64,
        scale: o.scale as f64,
        ..Default::default()
    };
    let styles = timed(&mut times, "style", || {
        load::style_for(&dom, base, encoding, &mut Sheets::default(), device)
    });
    let loaded = timed(&mut times, "images", || {
        images::load(&dom, &mut |url| resource(o, base, url))
    });
    let mut layout = Layout::new(&dom, &styles, o.width, LAYOUT_HEIGHT)
        .with_scale(o.scale)
        .with_images(loaded.images.sizes());
    shot::give(&mut layout, fonts);
    let tall = timed(&mut times, "layout", || shot::page_height(&mut layout));
    let cap = shot::max_height(o.width, o.scale);
    let view = RectF {
        x: 0.0,
        y: 0.0,
        w: o.width,
        // whole device rows, so the canvas covers the last row and trim sees no half-covered edge
        h: ((tall.min(cap) * o.scale).ceil().max(1.0)) / o.scale,
    };
    let d = shot::draw(&mut layout, &dom, &styles, (view, o.scale), &loaded.images);
    times.extend(d.times);
    let drawn_h = d.bitmap.height as f32 / o.scale;
    let mut list = timed(&mut times, "boxes", || {
        element_boxes(&mut layout, &dom, drawn_h, &loaded.images)
    });
    let margin = (MARGIN * o.scale).round() as usize;
    let t = timed(&mut times, "trim", || {
        trim(&d.bitmap, premultiplied(d.canvas), margin)
    });
    drop(d.bitmap);
    let (dx, dy) = (t.x as f32 / o.scale, t.y as f32 / o.scale);
    for b in &mut list {
        b.x -= dx;
        b.y -= dy;
    }
    let png = timed(&mut times, "png", || raster::encode_png(&t.bitmap))?;
    let webp = timed(&mut times, "webp", || encode_webp(&t.bitmap));
    let report = Report {
        width: t.bitmap.width as f32 / o.scale,
        height: t.bitmap.height as f32 / o.scale,
        device: (t.bitmap.width, t.bitmap.height),
        scale: o.scale,
        viewport_width: o.width,
        page_height: tall,
        cut: tall > cap,
        margin: MARGIN,
        offset: (dx, dy),
        times,
        cpu: rusage::cpu_time().saturating_sub(cpu),
        boxes: list,
    };
    Ok(Rendered {
        png,
        webp,
        json: json(&report),
        report,
    })
}

// the bytes of an image URL: the file a `--resource` names for it, or else one beside a file's page
fn resource(o: &Options, base: Option<&Path>, url: &str) -> Option<Vec<u8>> {
    if let Some((_, f)) = o.resources.iter().find(|(u, _)| u == url) {
        return load::read_file(f, MAX_FILE).ok();
    }
    images::beside(base?, url)
}

/// The page's bytes, from stdin for `-`, no more than a file may be.
fn input(path: &str) -> io::Result<Vec<u8>> {
    if path != "-" {
        return load::read_file(Path::new(path), MAX_FILE);
    }
    let mut v = Vec::new();
    io::stdin().take(MAX_FILE + 1).read_to_end(&mut v)?;
    if v.len() as u64 > MAX_FILE {
        return Err(io::Error::other(format!(
            "the input is more than the {MAX_FILE} bytes a page may be"
        )));
    }
    Ok(v)
}

/// Writes the three files under temporary names, registered to be removed if a limit is reached, then
/// renames them into place.
pub fn write_outputs(prefix: &str, r: &Rendered) -> io::Result<()> {
    let pid = std::process::id();
    let files: [(&str, &[u8]); 3] = [
        ("png", &r.png),
        ("webp", &r.webp),
        ("json", r.json.as_bytes()),
    ];
    let names: Vec<(String, String)> = files
        .iter()
        .map(|(ext, _)| {
            (
                format!("{prefix}.{ext}"),
                format!("{prefix}.{ext}.{pid}.tmp"),
            )
        })
        .collect();
    let written = names
        .iter()
        .zip(&files)
        .try_for_each(|((_, tmp), (_, bytes))| {
            limits::remove_on_limit(Path::new(tmp))?;
            std::fs::write(tmp, bytes)
        });
    if let Err(e) = written {
        for (_, tmp) in &names {
            let _ = std::fs::remove_file(tmp);
        }
        return Err(e);
    }
    limits::finishing();
    for (name, tmp) in &names {
        std::fs::rename(tmp, name)?;
    }
    Ok(())
}

fn run(o: &Options) -> io::Result<()> {
    if let Some(m) = o.max_mem {
        limits::limit_memory(m << 20);
    }
    if let Some(s) = o.max_cpu {
        limits::limit_cpu(s)?;
    }
    let t = Instant::now();
    let bytes = input(&o.path)?;
    let times = vec![("read", t.elapsed())];
    let base = (o.path != "-").then(|| Path::new(&o.path).parent().unwrap_or(Path::new(".")));
    let r = render(&bytes, base, o, times)?;
    write_outputs(&o.out, &r)
}

/// Runs `render` with the arguments after its name: 0 when it wrote its files, 1 when it failed, 2 for a
/// usage error, [`limits::EXIT_MEMORY`] or [`limits::EXIT_CPU`] at a limit.
pub fn main(args: &[&str]) -> ExitCode {
    let Some(o) = parse_args(args) else {
        eprintln!("usage: {}", USAGE.trim_end());
        eprint!("{}", crate::faces::USAGE);
        return ExitCode::from(2);
    };
    match run(&o) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("madcawl-shell: {e}");
            if crate::faces::is_usage(&e) {
                return ExitCode::from(2);
            }
            ExitCode::FAILURE
        }
    }
}
