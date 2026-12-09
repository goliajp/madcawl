//! Where the lines of an inline formatting context break, and how wide the context can be: words while
//! they fit, and white space at a line's end hanging as its `white-space` says.

use madcawl_text::{After, Kind as SegKind};

use super::collect::{EndWs, Ifc, ItemKind, Seg, collect};
use super::shape::shape;
use super::{LineRange, advance_at};
use crate::au::Au;
use crate::cx::Cx;

fn seg_width(s: &Seg) -> Au {
    s.lead + s.adv + s.trail
}

// the width segment `s` takes starting `at` from the start of its line
fn width_at(s: &Seg, at: Au) -> Au {
    s.lead + advance_at(s, at) + s.trail
}

// white space at a line's end that does not take room there: collapsible spaces are removed (CSS Text 3,
// 4.1.2 step 3), and spaces, other space separators and preserved tabs hang (step 4) unless `white-space`
// is `pre` or `break-spaces`
fn hangs(s: &Seg) -> bool {
    s.is_ws() && s.end_ws != EndWs::Keep
}

// the white space at a line's end hangs only as far as it overflows when the line ends at a forced break,
// whether a preserved newline or the end of the block (CSS Text 3, 5), and some of that white space is
// `pre-wrap` (4.1.2 step 4, 8.2). Collapsible spaces before the `pre-wrap` ones then go with them: step 1
// does not remove them, as preserved spaces follow; collecting drops a collapsible space after a preserved
// one, so none come after
fn hangs_conditionally(segs: &[Seg], end: usize, cond: bool) -> bool {
    cond && (end == segs.len() || segs[end - 1].kind == SegKind::Hard)
}

/// One line from segment `start` at `avail`: words while they fit, white space at its end hanging as its
/// `white-space` says, a word wider than the line alone on it, up to a mandatory break.
pub fn next_line(segs: &[Seg], start: usize, avail: Au) -> LineRange {
    // the white space at the line's end that may hang, and whether `pre-wrap` makes some of it hang only
    // where it overflows
    let (mut w, mut hang, mut cond) = (Au::ZERO, Au::ZERO, false);
    let mut k = start;
    while k < segs.len() {
        let word = k;
        let (mut ww, mut wh, mut wc, mut text) = (Au::ZERO, Au::ZERO, false, false);
        while k < segs.len() {
            let s = &segs[k];
            let a = width_at(s, w + ww);
            match s.kind {
                // a forced break takes no room and leaves the white space before it at the line's end
                SegKind::Hard => {}
                _ if hangs(s) => {
                    wh += a;
                    wc |= s.end_ws == EndWs::HangUnlessForced;
                }
                _ => (wh, wc, text) = (Au::ZERO, false, true),
            }
            ww += a;
            k += 1;
            if s.after != After::Join {
                break;
            }
        }
        if word > start && text && w + ww - wh > avail {
            return LineRange {
                segs: start..word,
                width: w - hang,
            };
        }
        w += ww;
        (hang, cond) = if text {
            (wh, wc)
        } else {
            (hang + wh, cond || wc)
        };
        if segs[k - 1].after == After::Mandatory {
            break;
        }
    }
    let width = if !(k > start && hangs_conditionally(segs, k, cond)) {
        w - hang
    } else if w <= avail {
        w
    } else {
        (w - hang).max(avail)
    };
    LineRange {
        segs: start..k,
        width,
    }
}

/// The narrowest and widest the context can be: its widest word, and its widest line with no breaks but
/// the forced ones.
pub fn content_widths(cx: &mut Cx, b: u32, cw: Au) -> (Au, Au) {
    let mut ifc = Ifc::default();
    collect(cx, b, &mut ifc);
    let mut widths = Vec::with_capacity(ifc.items.len());
    for it in &ifc.items {
        widths.push(if it.kind == ItemKind::Atomic {
            crate::intrinsic::margin_box_widths(cx, it.b, cw).1
        } else {
            Au::ZERO
        });
    }
    shape(cx, b, &mut ifc, &widths);
    let (mut min, mut max) = (Au::ZERO, Au::ZERO);
    // as in `next_line`; `whang` is the white space hanging at the current word's end
    let (mut line, mut word, mut hang, mut whang) = (Au::ZERO, Au::ZERO, Au::ZERO, Au::ZERO);
    let mut cond = false;
    for (k, s) in ifc.segs.iter().enumerate() {
        let a = if ifc.items[s.item].kind == ItemKind::Atomic {
            s.lead + crate::intrinsic::margin_box_widths(cx, ifc.items[s.item].b, cw).0 + s.trail
        } else {
            seg_width(s)
        };
        let at_line = width_at(s, line);
        match s.kind {
            SegKind::Hard => {}
            _ if hangs(s) => {
                hang += at_line;
                whang += a;
                cond |= s.end_ws == EndWs::HangUnlessForced;
            }
            _ => (hang, whang, cond) = (Au::ZERO, Au::ZERO, false),
        }
        word += a;
        line += at_line;
        if s.after != After::Join {
            min = min.max(word - whang);
            (word, whang) = (Au::ZERO, Au::ZERO);
        }
        let end = k + 1 == ifc.segs.len();
        if s.after == After::Mandatory || end {
            // white space hanging only where it overflows counts in the widest line, not in the narrowest
            // word (CSS Text 3, 8.2)
            let kept = hangs_conditionally(&ifc.segs, k + 1, cond);
            max = max.max(if kept { line } else { line - hang });
            (line, hang, cond) = (Au::ZERO, Au::ZERO, false);
        }
    }
    min = min.max(word - whang);
    // floats sit side by side at most
    for &(_, f) in &ifc.floats {
        let (a, z) = crate::intrinsic::margin_box_widths(cx, f, cw);
        min = min.max(a);
        max += z;
    }
    (min, max)
}
