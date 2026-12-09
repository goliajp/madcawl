//! Which sizes of a fragment what it holds decides, from its element's computed style and its parent
//! fragment's: the judge leaves an edge sized by what lies past the cut out only where it is such a size.

use madcawl_css::style::{ComputedStyle, Display, Float, Position, Size, SizeKw, Styles};
use madcawl_dom::NodeId;

use crate::model::{HEIGHT_BY_CONTENT, Kind, WIDTH_BY_CONTENT};

/// What a fragment's children take from it: its [`crate::model::Rec::fit`] and its element's display.
#[derive(Clone, Copy, Default)]
pub(super) struct Up {
    pub fit: u8,
    pub display: Option<Display>,
}

// a keyword width or height the content decides; `-webkit-fill-available` fills the container
fn by_content(s: Size) -> bool {
    matches!(s, Size::Kw(k) if k != SizeKw::Stretch && k != SizeKw::None)
}

fn intrinsic(s: Size) -> bool {
    matches!(
        s,
        Size::Kw(SizeKw::MinContent | SizeKw::MaxContent | SizeKw::FitContent)
    )
}

fn out_of_flow(s: &ComputedStyle) -> bool {
    matches!(s.position, Position::Absolute | Position::Fixed)
}

// set on both sides by the insets: an absolutely positioned box's width (left and right) or height (top
// and bottom) then follows its containing block
fn both_insets(s: &ComputedStyle, a: usize, b: usize) -> bool {
    let i = &s.place.inset;
    out_of_flow(s) && !by_content(i[a]) && !by_content(i[b])
}

// an `auto` width shrinks to fit the content: floats, atomic inlines, tables, out-of-flow boxes and flex
// and grid items
fn shrinks(s: &ComputedStyle, parent: Option<Display>) -> bool {
    use Display::*;
    s.float != Float::None
        || matches!(
            s.display,
            InlineBlock | InlineTable | InlineFlex | InlineGrid | WebkitInlineBox | Table
        )
        || out_of_flow(s) && !both_insets(s, 3, 1)
        || parent.is_some_and(Display::lays_out_items)
}

/// The fit of a fragment of `kind` for `node` under a parent `up`, and what its children take from it.
pub(super) fn of(styles: &Styles, node: Option<NodeId>, kind: Kind, up: Up) -> (u8, Up) {
    let parent_w = up.fit & WIDTH_BY_CONTENT != 0;
    let style = node.and_then(|n| styles.get(n));
    let fit = match (kind, style) {
        (Kind::Text, _) => WIDTH_BY_CONTENT | HEIGHT_BY_CONTENT,
        // a line is as wide as the box it is in, and as tall as what is on it
        (Kind::Line, _) => (up.fit & WIDTH_BY_CONTENT) | HEIGHT_BY_CONTENT,
        (Kind::Box, None) => {
            let w = parent_w || up.display.is_some_and(Display::lays_out_items);
            (u8::from(w) * WIDTH_BY_CONTENT) | HEIGHT_BY_CONTENT
        }
        (Kind::Box, Some(s)) => {
            let (w, h) = (s.boxm.width, s.boxm.height);
            let pct = matches!(w, Size::Lp(l) if l.has_pct());
            let by_w = s.display == Display::TableCell
                || intrinsic(w)
                || by_content(w) && (parent_w || shrinks(s, up.display))
                || pct && parent_w;
            let by_h = by_content(h) && !both_insets(s, 0, 2);
            (u8::from(by_w) * WIDTH_BY_CONTENT) | (u8::from(by_h) * HEIGHT_BY_CONTENT)
        }
    };
    let display = match kind {
        Kind::Box => style.map(|s| s.display),
        _ => None,
    };
    (fit, Up { fit, display })
}

#[cfg(test)]
mod tests {
    use super::super::{Dumper, Setup};
    use crate::model::{HEIGHT_BY_CONTENT as H, Kind, NONE, WIDTH_BY_CONTENT as W};

    // the fits of the element boxes of a page of a div holding a p, after the html and body boxes
    fn fits(css: &str) -> Vec<u8> {
        let dir =
            std::env::temp_dir().join(format!("madcawl-crosscheck-fit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        let path = dir.join("page.html");
        let html =
            format!("<!doctype html><style>{css}</style><body><div id=a><p id=b>x</p></div>");
        std::fs::write(&path, html).expect("the page");
        let setup = Setup {
            viewport: (800.0, 600.0),
            scale: 1.0,
            root: None,
            full: false,
        };
        let page = Dumper::new(setup, &[], None).expect("faces").page(&path);
        std::fs::remove_dir_all(&dir).expect("removed");
        assert_eq!(page.error, None);
        page.recs
            .iter()
            .filter(|r| r.kind == Kind::Box && r.node != NONE)
            .skip(2)
            .map(|r| r.fit)
            .collect()
    }

    #[test]
    fn a_block_in_the_flow_follows_its_container_and_a_float_its_content() {
        assert_eq!(fits(""), [H, H]);
        assert_eq!(fits("#a{float:left}"), [W | H, W | H]);
        assert_eq!(fits("#a{float:left;width:50px}"), [H, H]);
        assert_eq!(fits("#a{display:inline-block;height:9px}"), [W, W | H]);
        assert_eq!(fits("#a{display:flex}"), [H, W | H]);
        let table = fits("#a{display:table}");
        assert!(
            table.len() >= 2 && table.iter().all(|&f| f == W | H),
            "{table:?}"
        );
        assert_eq!(fits("#a{position:absolute;left:0;right:0}"), [H, H]);
        assert_eq!(fits("#a{position:absolute;left:0}"), [W | H, W | H]);
        assert_eq!(fits("#a{position:absolute;top:0;bottom:0}"), [W, W | H]);
        assert_eq!(fits("#b{width:max-content}"), [H, W | H]);
    }
}
