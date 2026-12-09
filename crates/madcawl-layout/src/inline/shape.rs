//! The collected text of an inline formatting context shaped into segments: their advances, the tab stops
//! of preserved tabs, the faces their text falls back to, and the inline-start and inline-end edges of the
//! inline boxes on them.

use madcawl_text::{After, Direction, Kind as SegKind, Shaper, Span, Style};

use super::collect::{EndWs, Ifc, ItemKind, Seg, TAB_SIZE};
use crate::au::Au;
use crate::cx::Cx;

/// Shapes the collected text; `atomic` gives each atomic item's margin box width, by item.
pub fn shape(cx: &mut Cx, root: u32, ifc: &mut Ifc, atomic: &[Au]) {
    ifc.spans.clear();
    for it in &ifc.items {
        let f = cx.font(it.b);
        ifc.spans.push(Span {
            range: it.range.clone(),
            style: Style {
                face: f.face,
                size: f.size,
                features: 0,
            },
        });
    }
    let dir = match cx.style(root).text.direction {
        madcawl_css::style::Direction::Rtl => Direction::Rtl,
        madcawl_css::style::Direction::Ltr => Direction::Ltr,
    };
    cx.para.shape(cx.shaper, &ifc.text, &ifc.spans, dir);
    segments(cx, ifc, atomic);
    tab_stops(cx, ifc);
    for k in 0..ifc.segs.len() {
        let it = &ifc.items[ifc.segs[k].item];
        if it.kind == ItemKind::Text {
            let shaped = ifc.segs[k].shaped.clone();
            ifc.segs[k].fallback = crate::style::fallback_extent(cx, it.b, shaped);
        }
    }
    box_edges(ifc);
}

// the segments of the shaped paragraph, with their advances and break opportunities
fn segments(cx: &mut Cx, ifc: &mut Ifc, atomic: &[Au]) {
    ifc.segs.clear();
    for s in cx.para.segments() {
        let item = &ifc.items[s.span];
        let adv = match item.kind {
            ItemKind::Atomic => atomic[s.span],
            ItemKind::Break => Au::ZERO,
            ItemKind::Text => Au::from_px(s.advance()),
        };
        // a break opportunity in text that does not wrap is none
        let after = match s.after {
            After::Break if !item.wrap || !ascii_break(&ifc.text, s.range.end) => After::Join,
            a => a,
        };
        let seg = Seg {
            range: s.range.clone(),
            item: s.span,
            kind: s.kind,
            after,
            adv,
            lead: Au::ZERO,
            trail: Au::ZERO,
            fallback: None,
            tab: Au::ZERO,
            end_ws: item.end_ws,
            shaped: s.shaped.clone(),
        };
        // `break-spaces` wraps after every preserved space (CSS Text 3, 3, the definition of `break-spaces`)
        if item.kind == ItemKind::Text
            && item.wrap
            && item.end_ws == EndWs::Keep
            && s.kind == SegKind::Space
            && s.range.len() > 1
        {
            split_spaces(cx.shaper, ifc, seg, s.level & 1 == 1);
        } else {
            ifc.segs.push(seg);
        }
    }
}

// a `break-spaces` run of spaces as one segment a space, each with a break opportunity after it
fn split_spaces(shaper: &mut Shaper, ifc: &mut Ifc, seg: Seg, rtl: bool) {
    let style = ifc.spans[seg.item].style;
    for at in seg.range.clone() {
        let one = shaper.shape_word(&ifc.text[at..at + 1], &style, rtl);
        ifc.segs.push(Seg {
            range: at..at + 1,
            after: if at + 1 == seg.range.end {
                seg.after
            } else {
                After::Break
            },
            adv: Au::from_px(one.advance),
            shaped: Some(one),
            ..seg.clone()
        });
    }
}

// only a preserved tab is left in the text: collapsing white space turns the others into spaces
fn tab_stops(cx: &mut Cx, ifc: &mut Ifc) {
    for k in 0..ifc.segs.len() {
        let s = &ifc.segs[k];
        if ifc.items[s.item].kind != ItemKind::Text || ifc.text[s.range.clone()] != [0x09] {
            continue;
        }
        let style = ifc.spans[s.item].style;
        let space = cx.shaper.shape_word(&[0x20], &style, false).advance;
        let interval = Au::from_px(space * TAB_SIZE as f32);
        ifc.segs[k].tab = interval;
        ifc.segs[k].adv = interval;
    }
}

// the segments each inline box starts and ends in, which carry its inline-start and inline-end edges
fn box_edges(ifc: &mut Ifc) {
    for k in 0..ifc.boxes.len() {
        let r = ifc.boxes[k].range.clone();
        if r.is_empty() {
            // an empty box's borders and padding come before what follows it
            let at = ifc.segs.partition_point(|s| s.range.start < r.start);
            let ib = &ifc.boxes[k];
            if let Some(s) = ifc.segs.get_mut(at) {
                s.lead += ib.start.0 + ib.start.1 + ib.end.0 + ib.end.1;
            }
            continue;
        }
        let first = ifc.segs.partition_point(|s| s.range.end <= r.start);
        let last = ifc.segs.partition_point(|s| s.range.start < r.end);
        if first >= last {
            continue;
        }
        let ib = &mut ifc.boxes[k];
        ib.segs = Some((first, last - 1));
        ifc.segs[first].lead += ib.start.0 + ib.start.1;
        ifc.segs[last - 1].trail += ib.end.0 + ib.end.1;
    }
}

// between two printable ASCII characters WebKit breaks only after `-` and `?` before a letter or digit, and
// before an opening bracket after one; a break UAX #14 finds anywhere else between them (after `/`, `%`,
// before `$` and the like) is not taken
fn ascii_break(text: &[u16], at: usize) -> bool {
    let (Some(&a), Some(&b)) = (text.get(at.wrapping_sub(1)), text.get(at)) else {
        return true;
    };
    let graphic = |u: u16| (0x21..=0x7e).contains(&u);
    if !graphic(a) || !graphic(b) {
        return true;
    }
    let (a, b) = (a as u8, b as u8);
    matches!(a, b'-' | b'?') && b.is_ascii_alphanumeric()
        || matches!(b, b'(' | b'[' | b'{' | b'<') && a.is_ascii_alphanumeric()
}
