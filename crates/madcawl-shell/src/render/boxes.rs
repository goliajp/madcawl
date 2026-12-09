//! The boxes of a page's links and images, read from its fragment tree: a link broken over lines has one
//! fragment, and so one box, on each line.

use madcawl_dom::{Dom, NodeId};
use madcawl_html::Namespace;
use madcawl_layout::{FragKind, Layout};
use madcawl_paint::PageImages;
use madcawl_str::{Atom, DomString, atom};

/// One fragment of an `a` or `img` element, in CSS px from the page's top left.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementBox {
    pub tag: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// `href` of an `a`, `src` of an `img`, when it has one
    pub url: Option<String>,
    /// `alt` of an `img`
    pub alt: Option<String>,
    /// For an `img`, its natural size in pixels when its image loaded and decoded, `None` when it did not;
    /// `None` for an `a`
    pub natural: Option<(u32, u32)>,
}

/// The string as UTF-8, lone surrogates as U+FFFD.
fn utf8(s: &DomString) -> String {
    match s.as_ascii_str() {
        Some(a) => a.to_owned(),
        None => {
            let mut v = Vec::new();
            s.write_wtf8(&mut v);
            String::from_utf8_lossy(&v).into_owned()
        }
    }
}

fn attr(dom: &Dom, el: NodeId, name: Atom) -> Option<String> {
    dom.attribute(el, name).map(utf8)
}

/// Every fragment of an HTML `a` or `img` element whose top is above `bottom`, in tree order.
pub fn element_boxes(
    layout: &mut Layout,
    dom: &Dom,
    bottom: f32,
    images: &PageImages,
) -> Vec<ElementBox> {
    let mut out = Vec::new();
    let Some(root) = layout.fragments() else {
        return out;
    };
    root.frag.walk(|at, f| {
        let Some(el) = f.node.filter(|_| f.kind == FragKind::Box) else {
            return;
        };
        if dom.namespace(el) != Some(Namespace::Html) {
            return;
        }
        let (tag, url, alt) = match dom.local_name(el) {
            Some(n) if n == atom!("a") => ("a", attr(dom, el, atom!("href")), None),
            Some(n) if n == atom!("img") => (
                "img",
                attr(dom, el, atom!("src")),
                attr(dom, el, atom!("alt")),
            ),
            _ => return,
        };
        let y = (root.offset.y + at.y).px();
        if y >= bottom {
            return;
        }
        out.push(ElementBox {
            tag,
            x: (root.offset.x + at.x).px(),
            y,
            w: f.size.w.px(),
            h: f.size.h.px(),
            url,
            alt,
            natural: images.get(el).map(|i| (i.width, i.height)),
        });
    });
    out
}
