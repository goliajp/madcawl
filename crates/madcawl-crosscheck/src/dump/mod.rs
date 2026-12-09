//! A page laid out and painted by the implementation this build has, dumped: its fragments, its
//! paragraphs' glyphs, the painted bitmap, the glyphs alone as coverage, and, over the own faces, every
//! glyph's ink box.
//!
//! The own faces are given every font file of the system's font directories and the files named, with
//! the generic families mapped to the files CoreText maps them to; CoreText is given the files named, for
//! this process. A paragraph whose glyphs come from a face the other side does not use shows up as such in
//! [`Para`] and is excluded by the judge.

use std::path::{Path, PathBuf};

use madcawl_css::style::Device;
use madcawl_layout::Layout;
use madcawl_paint::{DisplayList, Entry, Item, Raster, RectF, Rgba, paint};
use madcawl_text::Fonts;

use crate::model::{IRect, Page};
use crate::page;

mod texts;
use texts::{Texts, walk};

#[cfg(all(target_os = "macos", not(feature = "own")))]
#[path = "../../../madcawl-shell/src/reftest/font.rs"]
mod font;

/// Whether this build draws with the own faces and raster.
pub const OWN: bool = !madcawl_text::CORE_TEXT;

/// The system the pages are drawn on, as its version file names it (CoreText's output changes with it);
/// empty where there is no such file.
pub fn system() -> String {
    let Ok(t) = std::fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist") else {
        return String::new();
    };
    let value = |key: &str| {
        let rest = &t[t.find(&format!("<key>{key}</key>"))?..];
        let start = rest.find("<string>")? + "<string>".len();
        let end = rest[start..].find("</string>")?;
        Some(rest[start..start + end].to_owned())
    };
    match (value("ProductVersion"), value("ProductBuildVersion")) {
        (Some(v), Some(b)) => format!("macOS {v} ({b})"),
        _ => String::new(),
    }
}

/// The font directories the own faces are read from.
#[cfg(any(not(target_os = "macos"), feature = "own"))]
const SYSTEM_DIRS: [&str; 2] = ["/System/Library/Fonts", "/Library/Fonts"];

/// The families searched first for a character a face lacks, the one CoreText most often takes for
/// the default serif face first; after them every face in path order, the last-resort face last.
#[cfg(any(not(target_os = "macos"), feature = "own"))]
const FALLBACK: [&str; 1] = ["Times New Roman"];

/// The families CoreText gives the generic families; the own faces are given the same.
#[cfg(any(not(target_os = "macos"), feature = "own"))]
const GENERICS: [(&str, &str); 5] = [
    ("serif", "Times"),
    ("sans-serif", "Helvetica"),
    ("monospace", "Menlo"),
    ("cursive", "Apple Chancery"),
    ("fantasy", "Papyrus"),
];

/// How pages are laid out and painted: the viewport in CSS px, device pixels per CSS px, the root
/// stylesheet paths from `/` are read below, and how much of the page is painted.
pub struct Setup {
    pub viewport: (f32, f32),
    pub scale: f32,
    pub root: Option<PathBuf>,
    /// Paint the whole layout height (to the largest bitmap drawn) rather than the viewport
    pub full: bool,
}

/// Dumps pages one after another with one set of faces.
pub struct Dumper {
    setup: Setup,
    fonts: Fonts,
}

impl Dumper {
    /// A dumper with the font files `extra` added to what the implementation has.
    pub fn new(setup: Setup, extra: &[PathBuf]) -> Result<Dumper, String> {
        #[allow(unused_mut)]
        let mut fonts = Fonts::new();
        #[cfg(any(not(target_os = "macos"), feature = "own"))]
        {
            let mut files = Vec::new();
            for d in SYSTEM_DIRS {
                font_files(Path::new(d), 4, &mut files).map_err(|e| format!("{d}: {e}"))?;
            }
            if files.is_empty() {
                return Err(format!("no font files in {}", SYSTEM_DIRS.join(", ")));
            }
            files.sort();
            // a face with a glyph for every character, searched last, as CoreText does
            files.sort_by_key(|f| f.file_stem().is_some_and(|s| s == "LastResort"));
            for f in &files {
                fonts
                    .add_file(f)
                    .map_err(|e| format!("{}: {e}", f.display()))?;
            }
            for f in extra {
                if fonts
                    .add_file(f)
                    .map_err(|e| format!("{}: {e}", f.display()))?
                    == 0
                {
                    return Err(format!("{} holds no font", f.display()));
                }
            }
            for (g, fam) in GENERICS {
                fonts.set_generic(g, fam);
            }
            fonts.set_fallback(&FALLBACK);
        }
        #[cfg(all(target_os = "macos", not(feature = "own")))]
        for f in extra {
            if !font::register_font(f) {
                return Err(format!("cannot register the font {}", f.display()));
            }
        }
        Ok(Dumper { setup, fonts })
    }

    /// The page at `path`; a page that cannot be read has only its error.
    pub fn page(&mut self, path: &Path) -> Page {
        self.laid_out(path, dump).unwrap_or_else(|e| Page {
            error: Some(e),
            ..Page::default()
        })
    }

    /// Each paragraph of the page at `path` as a line: its number, its text and its glyphs (face and id).
    pub fn glyphs(&mut self, path: &Path) -> Result<Vec<String>, String> {
        self.laid_out(path, |_, layout, _, _| {
            layout.fragments();
            Texts::new(layout).listing(layout)
        })
    }

    // `f` over the page at `path` loaded and given this dumper's faces
    fn laid_out<R>(
        &mut self,
        path: &Path,
        f: impl FnOnce(&Setup, &mut Layout, &madcawl_dom::Dom, &madcawl_css::style::Styles) -> R,
    ) -> Result<R, String> {
        let (w, h) = self.setup.viewport;
        let device = Device {
            width: w as f64,
            height: h as f64,
            scale: self.setup.scale as f64,
            ..Device::default()
        };
        let (dom, styles) =
            page::load(path, self.setup.root.as_deref(), device).map_err(|e| e.to_string())?;
        let mut layout = Layout::new(&dom, &styles, w, h).with_scale(self.setup.scale);
        std::mem::swap(&mut layout.shaper().fonts, &mut self.fonts);
        let r = f(&self.setup, &mut layout, &dom, &styles);
        std::mem::swap(&mut layout.shaper().fonts, &mut self.fonts);
        Ok(r)
    }
}

fn dump(
    setup: &Setup,
    layout: &mut Layout,
    dom: &madcawl_dom::Dom,
    styles: &madcawl_css::style::Styles,
) -> Page {
    let (w, h) = setup.viewport;
    let scale = setup.scale;
    // laid out first, as painting finds it
    let root = layout.fragments().cloned();
    let mut texts = Texts::new(layout);
    let paras = texts.paras(layout);
    let (mut recs, mut height) = (Vec::new(), 0.0);
    if let Some(root) = root {
        let o = root.frag.overflow;
        height = (root.offset.y + o.y + o.h).px();
        walk(&root.frag, root.offset, 0, &mut texts, &mut recs);
    }
    // the raster cuts a taller view at its largest bitmap
    let view = RectF {
        x: 0.0,
        y: 0.0,
        w,
        h: if setup.full { height.max(h) } else { h },
    };
    let list = paint(layout, dom, styles, Some(view));
    let raster = Raster { view, scale };
    let fonts = &mut layout.shaper().fonts;
    let bm = raster.draw(&list, fonts);
    let alone = glyphs_alone(&list);
    let text = alpha_of(&raster, &alone, fonts);
    let device = |r: RectF| IRect {
        x0: ((r.x - view.x) * scale).floor() as i32,
        y0: ((r.y - view.y) * scale).floor() as i32,
        x1: ((r.right() - view.x) * scale).ceil() as i32,
        y1: ((r.bottom() - view.y) * scale).ceil() as i32,
    };
    let clip_of = |e: &Entry| (e.clip != 0).then(|| device(list.clips[e.clip as usize].rect));
    let mut nontext = Vec::new();
    for e in &list.entries {
        if matches!(e.item, Item::Glyphs { .. }) {
            continue;
        }
        let mut r = device(e.bounds).widen(1);
        if let Some(c) = clip_of(e) {
            r = clip(r, &c.widen(1));
        }
        if !r.is_empty() {
            nontext.push(r);
        }
    }
    let ink = ink_boxes(&list, fonts, view, scale, (bm.width, bm.height), &clip_of);
    Page {
        error: None,
        scale,
        height,
        recs,
        paras,
        ink,
        nontext,
        width_px: bm.width,
        height_px: bm.height,
        bitmap: bm.data,
        text,
    }
}

// the font files below `dir`, `depth` levels down at most; a directory that cannot be read is an error
#[cfg(any(not(target_os = "macos"), feature = "own"))]
fn font_files(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            if depth > 0 {
                font_files(&p, depth - 1, out)?;
            }
        } else if p.extension().is_some_and(|x| {
            ["ttf", "otf", "ttc", "otc"]
                .iter()
                .any(|k| x.eq_ignore_ascii_case(k))
        }) {
            out.push(p);
        }
    }
    Ok(())
}

// the alpha of `list` drawn on nothing: its coverage
fn alpha_of(raster: &Raster, list: &DisplayList, fonts: &mut Fonts) -> Vec<u8> {
    let bm = raster.draw(list, fonts);
    bm.data.as_chunks::<4>().0.iter().map(|p| p[3]).collect()
}

fn clip(r: IRect, c: &IRect) -> IRect {
    IRect {
        x0: r.x0.max(c.x0),
        y0: r.y0.max(c.y0),
        x1: r.x1.min(c.x1),
        y1: r.y1.min(c.y1),
    }
}

// the list's glyph runs alone, opaque black, on nothing
fn glyphs_alone(list: &DisplayList) -> DisplayList {
    let entries = list
        .entries
        .iter()
        .filter_map(|e| match &e.item {
            Item::Glyphs {
                face, size, glyphs, ..
            } => Some(Entry {
                item: Item::Glyphs {
                    face: *face,
                    size: *size,
                    color: Rgba::BLACK,
                    glyphs: glyphs.clone(),
                },
                bounds: e.bounds,
                clip: e.clip,
            }),
            _ => None,
        })
        .collect();
    DisplayList {
        canvas: Rgba([0, 0, 0, 0]),
        entries,
        glyphs: list.glyphs.clone(),
        clips: list.clips.clone(),
        images: Vec::new(),
        dropped: list.dropped,
        culled: list.culled,
    }
}

// every glyph's ink box as the own raster places it: the pen's x at a quarter pixel, the baseline on a
// whole one, the mask's inked pixels only
#[cfg(any(not(target_os = "macos"), feature = "own"))]
fn ink_boxes(
    list: &DisplayList,
    fonts: &Fonts,
    view: RectF,
    scale: f32,
    (w, h): (usize, usize),
    clip_of: &dyn Fn(&Entry) -> Option<IRect>,
) -> Vec<IRect> {
    let mut out = Vec::new();
    let mut c = madcawl_text::Coverage::default();
    for e in &list.entries {
        let Item::Glyphs {
            face, size, glyphs, ..
        } = &e.item
        else {
            continue;
        };
        let size = size * scale;
        for g in &list.glyphs[glyphs.start as usize..glyphs.end as usize] {
            let (x, y) = ((g.x - view.x) * scale, (g.y - view.y) * scale);
            let quarters = (x * 4.0 + 0.5).floor();
            let whole_x = (quarters / 4.0).floor();
            let q = quarters - whole_x * 4.0;
            let base = (y + 0.5).floor() as i32;
            if !fonts.coverage(*face, g.id, size, q / 4.0, &mut c) {
                continue;
            }
            let Some(tight) = inked(&c) else { continue };
            let (ox, oy) = (whole_x as i32 + c.left, base - c.top);
            let mut r = IRect {
                x0: ox + tight.x0,
                y0: oy + tight.y0,
                x1: ox + tight.x1,
                y1: oy + tight.y1,
            };
            if let Some(cl) = clip_of(e) {
                r = clip(r, &cl);
            }
            let r = r.within(w, h);
            if !r.is_empty() {
                out.push(r);
            }
        }
    }
    out
}

// the CoreText side has no ink boxes: the judge takes the own side's
#[cfg(all(target_os = "macos", not(feature = "own")))]
fn ink_boxes(
    _: &DisplayList,
    _: &Fonts,
    _: RectF,
    _: f32,
    _: (usize, usize),
    _: &dyn Fn(&Entry) -> Option<IRect>,
) -> Vec<IRect> {
    Vec::new()
}

// the bounds of the mask's pixels with coverage, in mask pixels
#[cfg(any(not(target_os = "macos"), feature = "own"))]
fn inked(c: &madcawl_text::Coverage) -> Option<IRect> {
    let (w, mut r) = (c.width as usize, None::<IRect>);
    for (i, &v) in c.data.iter().enumerate() {
        if v == 0 {
            continue;
        }
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        let p = IRect {
            x0: x,
            y0: y,
            x1: x + 1,
            y1: y + 1,
        };
        r = Some(r.map_or(p, |q| q.union(&p)));
    }
    r
}
