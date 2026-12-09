//! A styled page laid out in the viewport and painted offscreen to a PNG: the first screen, or the whole
//! page as tall as its fragments reach. `command` is `madcawl-shell shot`: from the page's bytes to the
//! bitmap, each stage timed, the CPU time and memory it took written beside it.

use std::io::{self, Read as _, Write as _};
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use madcawl_html::Encoding;

use madcawl_css::style::Styles;
use madcawl_dom::Dom;
use madcawl_layout::Layout;
use madcawl_paint::raster::{self, MAX_PIXELS, MAX_SIDE};
use madcawl_paint::{Bitmap, PageImages, Raster, RectF, Rgba};
use madcawl_text::Fonts;

use crate::faces::{self, Faces};
use crate::images;
use crate::load::{self, Sheets};
use crate::rusage;

pub const VIEWPORT: (f32, f32) = (1280.0, 800.0);

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Device pixels per CSS px
    pub scale: f32,
    /// The whole page instead of the first screen
    pub full: bool,
}

/// What a shot drew and how long each stage took.
pub struct Shot {
    pub bitmap: Bitmap,
    pub entries: usize,
    pub glyphs: usize,
    pub dropped: u64,
    pub culled: u64,
    /// How far down the page's fragments reach, in CSS px
    pub page_height: f32,
    pub times: [(&'static str, Duration); 3],
}

/// The bottom of the lowest fragment on the page, in CSS px.
pub fn page_height(layout: &mut Layout) -> f32 {
    let Some(root) = layout.fragments() else {
        return 0.0;
    };
    let mut bottom = root.offset.y + root.frag.size.h;
    root.frag
        .walk(|at, f| bottom = bottom.max(root.offset.y + at.y + f.size.h));
    bottom.px()
}

/// What [`draw`] drew: the bitmap, the colour its canvas was filled with, the list's counts, and how long
/// painting and rastering took.
pub struct Drawn {
    pub bitmap: Bitmap,
    pub canvas: Rgba,
    pub entries: usize,
    pub glyphs: usize,
    pub dropped: u64,
    pub culled: u64,
    pub times: [(&'static str, Duration); 2],
}

/// Paints the `view` of a laid out page with its loaded `images` and rasters it at `scale`.
pub fn draw(
    layout: &mut Layout,
    dom: &Dom,
    styles: &Styles,
    (view, scale): (RectF, f32),
    images: &PageImages,
) -> Drawn {
    let t = Instant::now();
    let list = madcawl_paint::paint_with_images(layout, dom, styles, Some(view), images);
    let t_paint = t.elapsed();
    let t = Instant::now();
    let bitmap = Raster { view, scale }.draw(&list, &mut layout.shaper().fonts);
    let t_raster = t.elapsed();
    Drawn {
        bitmap,
        canvas: list.canvas,
        entries: list.entries.len(),
        glyphs: list.glyphs.len(),
        dropped: list.dropped,
        culled: list.culled,
        times: [("paint", t_paint), ("raster", t_raster)],
    }
}

/// The tallest view of a page `width` CSS px wide a bitmap at `scale` holds, in CSS px.
pub fn max_height(width: f32, scale: f32) -> f32 {
    (MAX_SIDE as f32).min(MAX_PIXELS as f32 / (width * scale)) / scale
}

/// Lays out, paints and rasters `dom` under `styles`.
pub fn shot(dom: &Dom, styles: &Styles, o: Options) -> Shot {
    shot_with(dom, styles, o, None)
}

/// Gives `layout` the faces `fonts` in place of its own, when there are any.
pub fn give(layout: &mut Layout, fonts: Option<Fonts>) {
    if let Some(f) = fonts {
        layout.shaper().fonts = f;
    }
}

/// [`shot`] drawn with the faces `fonts`, when given.
pub fn shot_with(dom: &Dom, styles: &Styles, o: Options, fonts: Option<Fonts>) -> Shot {
    shot_images(dom, styles, o, fonts, &PageImages::default())
}

/// [`shot_with`] with the page's loaded `images`.
pub fn shot_images(
    dom: &Dom,
    styles: &Styles,
    o: Options,
    fonts: Option<Fonts>,
    images: &PageImages,
) -> Shot {
    let t = Instant::now();
    let mut layout = Layout::new(dom, styles, VIEWPORT.0, VIEWPORT.1).with_images(images.sizes());
    give(&mut layout, fonts);
    let tall = page_height(&mut layout);
    let t_layout = t.elapsed();
    let h = if o.full {
        tall.max(VIEWPORT.1).min(max_height(VIEWPORT.0, o.scale))
    } else {
        VIEWPORT.1
    };
    let view = RectF {
        x: 0.0,
        y: 0.0,
        w: VIEWPORT.0,
        h,
    };
    let d = draw(&mut layout, dom, styles, (view, o.scale), images);
    Shot {
        bitmap: d.bitmap,
        entries: d.entries,
        glyphs: d.glyphs,
        dropped: d.dropped,
        culled: d.culled,
        page_height: tall,
        times: [("layout", t_layout), d.times[0], d.times[1]],
    }
}

pub fn write(s: &Shot, out: &Path) -> io::Result<()> {
    raster::write_png(&s.bitmap, out)
}

fn ms(d: Duration) -> String {
    format!("{:.2}", d.as_secs_f64() * 1e3)
}

/// Parses, styles, lays out, paints and rasters `bytes`, a page whose stylesheets and images are read from
/// beside `base`, with the faces `faces` gives, and writes the PNG to `out`. The lines it returns, `name value` each: the bitmap's size, the
/// list's counts, each stage's milliseconds, the first frame (from the bytes to the bitmap) in wall time
/// and in this process's CPU time, and the footprint once the bitmap is drawn.
pub fn command(
    bytes: &[u8],
    base: Option<&Path>,
    charset: Option<Encoding>,
    out: &Path,
    o: Options,
    faces: &Faces,
) -> io::Result<String> {
    let fonts = faces.load()?;
    let cpu = rusage::cpu_time();
    let start = Instant::now();
    let (dom, encoding) = load::parse(bytes, charset);
    let t_parse = start.elapsed();
    let t = Instant::now();
    let device = madcawl_css::style::Device {
        scale: o.scale as f64,
        ..Default::default()
    };
    let styles = load::style_for(&dom, base, encoding, &mut Sheets::default(), device);
    let t_style = t.elapsed();
    let loaded = images::load(&dom, &mut |url| base.and_then(|b| images::beside(b, url)));
    let s = shot_images(&dom, &styles, o, fonts, &loaded.images);
    let first = start.elapsed();
    let first_cpu = rusage::cpu_time().saturating_sub(cpu);
    let footprint = rusage::footprint();
    let t = Instant::now();
    write(&s, out)?;
    let t_png = t.elapsed();
    let mut e = format!(
        "size {}x{}\npage_height_px {:.0}\nentries {}\nglyphs {}\nculled {}\ndropped {}\n",
        s.bitmap.width, s.bitmap.height, s.page_height, s.entries, s.glyphs, s.culled, s.dropped
    );
    let stages = [("parse", t_parse), ("style", t_style)]
        .into_iter()
        .chain(s.times)
        .chain([("png", t_png)]);
    for (k, d) in stages {
        e.push_str(&format!("time_ms.{k} {}\n", ms(d)));
    }
    e.push_str(&format!(
        "time_ms.first_paint {}\ncpu_ms.first_paint {}\n",
        ms(first),
        ms(first_cpu)
    ));
    e.push_str(&format!(
        "footprint_bytes {footprint}\npeak_rss_bytes {}\n",
        rusage::peak_rss()
    ));
    Ok(e)
}

/// What `shot`'s command line asked for.
struct Args<'a> {
    path: &'a str,
    out: &'a str,
    charset: Option<Encoding>,
    o: Options,
    faces: Faces,
}

fn parse_args<'a>(args: &[&'a str]) -> Option<Args<'a>> {
    let [path, rest @ ..] = args else {
        return None;
    };
    let mut a = Args {
        path,
        out: "",
        charset: None,
        o: Options {
            scale: 2.0,
            full: false,
        },
        faces: Faces::default(),
    };
    let mut rest = rest.iter();
    while let Some(&opt) = rest.next() {
        if opt == "--full" {
            a.o.full = true;
            continue;
        }
        let v = *rest.next()?;
        match opt {
            "--charset" => a.charset = Some(Encoding::for_label(v.as_bytes())?),
            "-o" => a.out = v,
            "--scale" if matches!(v, "1" | "2") => a.o.scale = v.parse().ok()?,
            _ if a.faces.option(opt, v) => {}
            _ => return None,
        }
    }
    (!a.out.is_empty() && a.faces.complete()).then_some(a)
}

/// Runs `shot` with the arguments after its name: `None` for a usage error, which the caller reports.
pub fn main(args: &[&str]) -> Option<ExitCode> {
    let a = parse_args(args)?;
    let run = || -> io::Result<String> {
        let bytes = if a.path == "-" {
            let mut v = Vec::new();
            io::stdin().read_to_end(&mut v)?;
            v
        } else {
            std::fs::read(a.path)?
        };
        let base = (a.path != "-").then(|| Path::new(a.path).parent().unwrap_or(Path::new(".")));
        command(&bytes, base, a.charset, Path::new(a.out), a.o, &a.faces)
    };
    Some(match run() {
        Ok(e) => {
            let _ = io::stderr().write_all(e.as_bytes());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("madcawl-shell: {e}");
            if faces::is_usage(&e) {
                return None;
            }
            ExitCode::FAILURE
        }
    })
}
