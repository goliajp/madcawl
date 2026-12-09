#![allow(dead_code)]

use madcawl_css::style::{Device, Styles, style_document};
use madcawl_dom::{Dom, NodeId, NodeKind};
use madcawl_html::{DocumentParser, Options, Source, Step};
use madcawl_layout::{Layout, Rect};
use madcawl_str::atom;

pub fn parse(html: &str) -> Dom {
    let mut p = DocumentParser::new(Dom::new, Options::default(), Source::default());
    p.feed(html.as_bytes());
    p.end();
    assert_eq!(p.run(), Step::Done);
    p.into_sink()
}

pub fn style(dom: &Dom) -> Styles {
    style_document(dom, Device::default(), &mut |_| None)
}

/// The layout of `dom` in a viewport of `width` by `height`. Over madcawl-text's own faces it is given the
/// system's font files and the families CoreText gives the generic families, as the system gives CoreText
/// its fonts, so that the same page lays out over the same faces either way.
pub fn layout<'d>(dom: &'d Dom, styles: &'d Styles, width: f32, height: f32) -> Layout<'d> {
    #[allow(unused_mut)]
    let mut l = Layout::new(dom, styles, width, height);
    #[cfg(any(not(target_os = "macos"), feature = "own"))]
    system_fonts(&mut l.shaper().fonts);
    l
}

// madcawl-text's own faces built in without this crate's `own` would be given no fonts
#[cfg(all(target_os = "macos", not(feature = "own")))]
const _: () = assert!(
    madcawl_text::CORE_TEXT,
    "madcawl-text's own faces are built in: enable madcawl-layout's `own` so that they are given fonts"
);

/// Every font file under the system's font directory, the last-resort face last, with the generic families
/// mapped to the families CoreText maps them to.
#[cfg(any(not(target_os = "macos"), feature = "own"))]
fn system_fonts(fonts: &mut madcawl_text::Fonts) {
    use std::path::{Path, PathBuf};
    fn walk(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).expect("a font directory") {
            let p = e.expect("an entry").path();
            if p.is_dir() {
                if depth > 0 {
                    walk(&p, depth - 1, out);
                }
            } else if p.extension().is_some_and(|x| {
                ["ttf", "otf", "ttc", "otc"]
                    .iter()
                    .any(|k| x.eq_ignore_ascii_case(k))
            }) {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(Path::new("/System/Library/Fonts"), 4, &mut files);
    files.sort();
    files.push(pingfang());
    files.sort_by_key(|f| f.file_stem().is_some_and(|s| s == "LastResort"));
    for f in &files {
        fonts.add_file(f).expect("a readable font file");
    }
    for (g, fam) in [
        ("serif", "Times"),
        ("sans-serif", "Helvetica"),
        ("monospace", "Menlo"),
        ("cursive", "Apple Chancery"),
        ("fantasy", "Papyrus"),
        ("system-ui", "System Font"),
        ("ui-monospace", ".SF NS Mono"),
    ] {
        fonts.set_generic(g, fam);
    }
    // the faces CoreText most often falls back to: Times New Roman, and PingFang SC for Han
    fonts.set_fallback(&["Times New Roman", "PingFang SC"]);
}

/// PingFang, CoreText's fallback face for Han, which macOS keeps as a font asset outside its font directory.
#[cfg(any(not(target_os = "macos"), feature = "own"))]
fn pingfang() -> std::path::PathBuf {
    let assets = std::path::Path::new("/System/Library/AssetsV2");
    std::fs::read_dir(assets)
        .expect("the asset directory")
        .map(|e| e.expect("an entry").path())
        .filter(|d| {
            d.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("com_apple_MobileAsset_Font"))
        })
        .flat_map(|d| std::fs::read_dir(d).expect("a font asset directory"))
        .map(|e| e.expect("an entry").path().join("AssetData/PingFang.ttc"))
        .find(|f| f.is_file())
        .expect("PingFang.ttc among the font assets")
}

/// The element whose `id` is `id`.
pub fn by_id(dom: &Dom, id: &str) -> NodeId {
    dom.descendants(dom.document())
        .find(|&n| {
            dom.kind(n) == NodeKind::Element
                && dom.attribute(n, atom!("id")).and_then(|v| v.as_ascii_str()) == Some(id)
        })
        .unwrap_or_else(|| panic!("no #{id}"))
}

/// x, y, width, height in px.
pub fn px(r: Rect) -> [f32; 4] {
    [r.x.px(), r.y.px(), r.w.px(), r.h.px()]
}

pub fn rect(l: &mut Layout, dom: &Dom, id: &str) -> [f32; 4] {
    px(l.border_box(by_id(dom, id))
        .unwrap_or_else(|| panic!("#{id} has no box")))
}

/// The border box of every element, by its id or else its place in document order.
pub fn all_rects(l: &mut Layout, dom: &Dom) -> Vec<(String, Option<[f32; 4]>)> {
    let els: Vec<NodeId> = dom
        .descendants(dom.document())
        .filter(|&n| dom.kind(n) == NodeKind::Element)
        .collect();
    els.into_iter()
        .enumerate()
        .map(|(k, n)| {
            let id = dom.attribute(n, atom!("id")).and_then(|v| v.as_ascii_str());
            let name = id.map_or_else(|| format!("element {k}"), |i| format!("#{i}"));
            (name, l.border_box(n).map(px))
        })
        .collect()
}

/// Asserts that reusing last results gives every element the border box it has when every box is laid out
/// every time.
pub fn same_without_reuse(html: &str, width: f32, height: f32) {
    let dom = parse(html);
    let st = style(&dom);
    let mut on = layout(&dom, &st, width, height);
    let mut off = layout(&dom, &st, width, height);
    off.set_reuse(false);
    let (a, b) = (all_rects(&mut on, &dom), all_rects(&mut off, &dom));
    // a probe that lays nothing out, or reuses anyway, would compare nothing
    let c = off.counters();
    assert!(c.laid > 0 && c.reused == 0, "{c:?} without reuse in {html}");
    for ((id, x), (_, y)) in a.iter().zip(&b) {
        assert_eq!(x, y, "{id} with reuse, then without, in {html}");
    }
}
