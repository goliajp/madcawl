//! `madcawl-shell reftest`: reference tests, a test page and its
//! reference pages each painted offscreen and compared pixel by pixel.
//! Cases come one a line on stdin, tab-separated: an id, the test file,
//! the fuzzy allowance (`maxDifference` and `totalPixels`, each `lo-hi`
//! or one number), then pairs of `==` or `!=` and a reference file. A
//! result goes to stdout a line, written as soon as the case is judged:
//! the id, `pass`, `fail` or `error`, the pixels that differ and the
//! largest channel difference against the reference that decided it,
//! the milliseconds the case took, and a note: `uniform` when the test
//! page painted one color only, so a pass says little, or why the case
//! could not run. A case that crashes the process ends the run; the
//! caller starts again after the last id answered.
//!
//! A case passes as wptrunner judges it (see `verdict`): roughly, one
//! of its `==` references, if it has any, matches under the fuzzy
//! allowance (see [`Fuzzy::equal`]), and every `!=` reference differs;
//! colors are compared without alpha.
//!
//! Pages are styled and laid out in an 800x600 viewport at scale 1, as
//! WPT renders reference tests. A path in a stylesheet `href` that
//! starts with `/` is read from below `--root`, and with `--root` no
//! sheet outside it is read; `--font` registers a font file for this
//! process only, as the suites expect their test fonts installed. An
//! image's `src` is read the same way as a stylesheet's `href`, or
//! from a `data:` URL. A
//! `.xht` or `.xhtml` file gets what an XML parser would change in it
//! first, as far as `xhtml` goes; there is no XML parser.
//!
//! `--hashes <file>` writes a line to that file for every page painted:
//! its path, its size in device pixels and an FNV-1a hash of its
//! pixels, so two builds can be shown to paint the same pictures.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

use madcawl_css::decode_stylesheet;
use madcawl_css::style::{Device, style_document};
use madcawl_layout::Layout;
use madcawl_paint::{Bitmap, Raster, RectF};

use crate::{images, load};

mod case;
mod font;
mod verdict;
mod xhtml;

pub use case::{Case, Fuzzy};
pub use font::register_font;
use verdict::{Pic, verdict};

pub const VIEWPORT: (f32, f32) = (800.0, 600.0);
/// Reference pictures kept for later cases that share a reference.
const KEPT: usize = 32;

/// The pixels of `a` and `b` that differ in color, and the largest
/// channel difference; alpha is left out, as wptrunner compares RGB.
/// Pictures of another size differ everywhere.
pub fn compare(a: &Bitmap, b: &Bitmap) -> (u64, u8) {
    if (a.width, a.height) != (b.width, b.height) {
        return ((a.width * a.height).max(b.width * b.height) as u64, 255);
    }
    let (mut n, mut max) = (0u64, 0u8);
    for (p, q) in a
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.data.as_chunks::<4>().0)
    {
        let d = p[..3]
            .iter()
            .zip(&q[..3])
            .map(|(x, y)| x.abs_diff(*y))
            .max()
            .unwrap_or(0);
        if d > 0 {
            n += 1;
            max = max.max(d);
        }
    }
    (n, max)
}

/// `path` painted in the reference test viewport.
pub fn render(path: &Path, root: Option<&Path>) -> std::io::Result<Bitmap> {
    let mut bytes = load::read_file(path, load::MAX_FILE)?;
    if path.extension().is_some_and(|e| e == "xht" || e == "xhtml") {
        bytes = xhtml::as_html(&String::from_utf8_lossy(&bytes)).into_bytes();
    }
    let (dom, encoding) = load::parse(&bytes, None);
    let base = path.parent().unwrap_or(Path::new("/"));
    let (w, h) = VIEWPORT;
    let device = Device {
        width: w as f64,
        height: h as f64,
        ..Device::default()
    };
    let read = |href: &str| {
        let file = href.split(['?', '#']).next().unwrap_or("");
        let p = match (file.strip_prefix('/'), root) {
            (Some(rest), Some(r)) => r.join(rest),
            (Some(_), None) => return None,
            _ if file.contains(':') || file.is_empty() => return None,
            _ => base.join(file),
        };
        if root.is_some_and(|r| !within(&p, r)) {
            return None;
        }
        load::read_file(&p, load::MAX_FILE).ok()
    };
    let styles = style_document(&dom, device, &mut |href| {
        Some(decode_stylesheet(&read(href)?, None, Some(encoding)).0)
    });
    let loaded = images::load(&dom, &mut |url| read(url));
    let mut layout = Layout::new(&dom, &styles, w, h).with_images(loaded.images.sizes());
    let view = RectF {
        x: 0.0,
        y: 0.0,
        w,
        h,
    };
    let list = madcawl_paint::paint_with_images(&mut layout, &dom, &styles, Some(view), &loaded.images);
    Ok(Raster { view, scale: 1.0 }.draw(&list, &mut layout.shaper().fonts))
}

/// The FNV-1a 64-bit hash of `b`'s size and pixels.
pub fn bitmap_hash(b: &Bitmap) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let size = [b.width as u64, b.height as u64];
    for byte in size
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .chain(b.data.iter().copied())
    {
        h ^= u64::from(byte);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Paints pages for the cases, writing each picture's hash where asked.
struct Painter<'r, 'h> {
    root: Option<&'r Path>,
    hashes: Option<&'h mut dyn Write>,
}

impl Painter<'_, '_> {
    fn paint(&mut self, path: &Path) -> std::io::Result<Bitmap> {
        let b = render(path, self.root)?;
        if let Some(out) = self.hashes.as_mut() {
            writeln!(
                out,
                "{}\t{}x{}\t{:016x}",
                path.display(),
                b.width,
                b.height,
                bitmap_hash(&b)
            )?;
        }
        Ok(b)
    }
}

/// `p` with `.` and `..` resolved as written, links not looked at.
fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// Whether `p` stays below `root` once its `..` are resolved.
fn within(p: &Path, root: &Path) -> bool {
    lexical(p).starts_with(lexical(root))
}

/// The command: `[--root <dir>] [--font <file>]... [--hashes <file>]`,
/// cases on stdin, results on stdout. Err(None) for arguments it does
/// not take.
pub fn command(args: &[&str]) -> Result<(), Option<String>> {
    let mut root = None;
    let mut hashes = None;
    let mut it = args.iter();
    while let Some(&opt) = it.next() {
        match (opt, it.next()) {
            ("--root", Some(&d)) => root = Some(Path::new(d)),
            ("--hashes", Some(&f)) => {
                let file = std::fs::File::create(f).map_err(|e| Some(format!("{f}: {e}")))?;
                hashes = Some(std::io::BufWriter::new(file));
            }
            ("--font", Some(&f)) if register_font(Path::new(f)) => {}
            ("--font", Some(f)) => return Err(Some(format!("cannot register the font {f}"))),
            _ => return Err(None),
        }
    }
    let r = run(
        std::io::stdin().lock(),
        std::io::stdout().lock(),
        root,
        hashes.as_mut().map(|h| h as &mut dyn Write),
    );
    r.and_then(|()| hashes.map_or(Ok(()), |mut h| h.flush()))
        .map_err(|e| Some(e.to_string()))
}

/// Runs the cases read from `input`, a result line each to `out`, and a
/// line for each page painted to `hashes`.
pub fn run(
    input: impl BufRead,
    mut out: impl Write,
    root: Option<&Path>,
    hashes: Option<&mut dyn Write>,
) -> std::io::Result<()> {
    let mut painter = Painter { root, hashes };
    let mut kept: HashMap<PathBuf, Bitmap> = HashMap::new();
    for line in input.lines() {
        let line = line?;
        let Some(c) = Case::parse(&line) else {
            if !line.trim().is_empty() {
                writeln!(
                    out,
                    "{}\terror\t\t\t\tnot a case line",
                    line.split('\t').next().unwrap_or("")
                )?;
            }
            continue;
        };
        let t = Instant::now();
        let r = judge(&c, &mut painter, &mut kept);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        match r {
            Ok((ok, n, max, flat)) => {
                let (verdict, note) = (
                    if ok { "pass" } else { "fail" },
                    if flat { "uniform" } else { "" },
                );
                writeln!(out, "{}\t{verdict}\t{n}\t{max}\t{ms:.1}\t{note}", c.id)?
            }
            Err(e) => writeln!(out, "{}\terror\t\t\t{ms:.1}\t{e}", c.id)?,
        }
        out.flush()?;
    }
    Ok(())
}

/// Whether every pixel of `b` is the same.
pub fn uniform(b: &Bitmap) -> bool {
    let px = b.data.as_chunks::<4>().0;
    px.iter().all(|p| p == &px[0])
}

/// `path` painted, from `kept` or into it.
fn picture<'k>(
    kept: &'k mut HashMap<PathBuf, Bitmap>,
    path: &Path,
    painter: &mut Painter<'_, '_>,
) -> std::io::Result<&'k Bitmap> {
    if !kept.contains_key(path) {
        if kept.len() >= KEPT {
            kept.clear();
        }
        kept.insert(path.to_path_buf(), painter.paint(path)?);
    }
    Ok(&kept[path])
}

/// `a` and `b` painted, from `kept` or into it, and compared. Making
/// room keeps the other of the two.
fn diff(
    kept: &mut HashMap<PathBuf, Bitmap>,
    a: &Path,
    b: &Path,
    painter: &mut Painter<'_, '_>,
) -> std::io::Result<(u64, u8)> {
    for p in [a, b] {
        if !kept.contains_key(p) {
            if kept.len() >= KEPT {
                kept.retain(|k, _| k == a || k == b);
            }
            kept.insert(p.to_path_buf(), painter.paint(p)?);
        }
    }
    Ok(compare(&kept[a], &kept[b]))
}

/// Whether case `c` passes, with the difference that decided it and
/// whether the test page painted one color only. A reference no
/// comparison reached is not painted, and no pair is compared twice.
fn judge(
    c: &Case,
    painter: &mut Painter<'_, '_>,
    kept: &mut HashMap<PathBuf, Bitmap>,
) -> std::io::Result<(bool, u64, u8, bool)> {
    let test = painter.paint(&c.test)?;
    let flat = uniform(&test);
    let must: Vec<bool> = c.refs.iter().map(|(m, _)| *m).collect();
    let mut seen: HashMap<(Pic, Pic), (u64, u8)> = HashMap::new();
    let (ok, n, max) = verdict(&must, c.fuzzy, |a, b| {
        let key = match (a, b) {
            (Pic::Ref(_), Pic::Test) => (b, a),
            _ => (a, b),
        };
        if let Some(&d) = seen.get(&key) {
            return Ok(d);
        }
        let d = match key {
            (Pic::Test, Pic::Ref(i)) => compare(&test, picture(kept, &c.refs[i].1, painter)?),
            (Pic::Ref(i), Pic::Ref(j)) => diff(kept, &c.refs[i].1, &c.refs[j].1, painter)?,
            (_, Pic::Test) => unreachable!("the test page is never compared with itself"),
        };
        seen.insert(key, d);
        Ok(d)
    })?;
    Ok((ok, n, max, flat))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets_outside_the_root_are_not_read() {
        let root = Path::new("/w/root");
        assert!(within(Path::new("/w/root/a/../b.css"), root));
        assert!(!within(Path::new("/w/root/../etc/x.css"), root));
        assert!(!within(Path::new("/w/root/a/../../x.css"), root));
        assert!(!within(Path::new("/w/rootx/a.css"), root));
    }
}
