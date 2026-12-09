//! White space at the end of a line: where its segments go on the line, and which of them the line's
//! inline box fragments cover.
//!
//! Collapsible spaces at a line's end are removed (CSS Text 3, 4.1.2 step 3); spaces, other space
//! separators and preserved tabs left there hang or take room as `white-space` says (step 4). A hanging
//! glyph is still enclosed in its parent inline box (8.2), so only the removed spaces are outside the box
//! fragments.
//!
//! Bidi reordering puts the white space at a line's end at the paragraph's embedding level (UAX #9, L1), so
//! it comes last in the paragraph's direction, after the rest of the line in visual order (L2): in a right
//! to left paragraph it goes to the line's left. Layout otherwise places a line's segments left to right in
//! logical order, so that white space is moved there on its own; the removed spaces, which draw nothing and
//! are in no box, are left where logical order puts them.

use std::ops::Range;

use madcawl_text::Kind as SegKind;

use super::advance_at;
use super::collect::Seg;
use crate::au::Au;

// where the removed spaces at the end of `segs` start, and a forced break after them
fn removed_from(segs: &[Seg], text: &[u16]) -> usize {
    let hard = segs.last().is_some_and(|s| s.kind == SegKind::Hard);
    let before = segs.len() - usize::from(hard);
    let k = segs[..before]
        .iter()
        .rposition(|s| !s.collapsible_in(text))
        .map_or(0, |k| k + 1);
    if k == before { segs.len() } else { k }
}

/// How many of a line's segments its box fragments cover: all but the collapsible spaces removed at its
/// end, and the forced break after them; a line of only those keeps its first segment, as the line's start.
pub(super) fn kept(segs: &[Seg], text: &[u16]) -> usize {
    removed_from(segs, text).max(1)
}

/// The segments of a line in a right to left paragraph that bidi reordering moves to the line's left: the
/// white space at its end, but the removed spaces. A forced break after it takes no room and is left in
/// place, where an inline box ending at the break ends.
pub(super) fn moved(segs: &[Seg], text: &[u16]) -> Range<usize> {
    let mut end = removed_from(segs, text);
    if end > 0 && segs[end - 1].kind == SegKind::Hard {
        end -= 1;
    }
    let start = segs[..end]
        .iter()
        .rposition(|s| !s.is_ws())
        .map_or(0, |k| k + 1);
    start..end
}

/// Each segment's x before its lead, after its lead, and after its advance, for a line from `x0` whose
/// content without the white space hanging at its end is `width` wide. Segments `moved` (in a right to left
/// paragraph) go to the left of the rest, which ends at `x0 + width`, in reverse order.
pub(super) fn positions(segs: &[Seg], x0: Au, width: Au, moved: Range<usize>) -> Vec<(Au, Au, Au)> {
    let mut x = x0;
    let mut xs: Vec<(Au, Au, Au)> = segs
        .iter()
        .map(|s| {
            let before = x;
            let start = before + s.lead;
            let adv = advance_at(s, before - x0);
            x = start + adv + s.trail;
            (before, start, start + adv)
        })
        .collect();
    if moved.is_empty() {
        return xs;
    }
    // the rest is as wide as the line's content without the moved segments
    let rest = xs[moved.start].0 - x0;
    let dx = width - rest;
    for (k, x) in xs.iter_mut().enumerate() {
        if !moved.contains(&k) {
            *x = (x.0 + dx, x.1 + dx, x.2 + dx);
        }
    }
    let mut at = x0 + dx;
    for k in moved {
        let (b, s, e) = xs[k];
        let w = e + segs[k].trail - b;
        let shift = at - w - b;
        xs[k] = (b + shift, s + shift, e + shift);
        at -= w;
    }
    xs
}

/// Where the line ends on the right: after the rightmost segment and its trailing edges.
pub(super) fn line_end(segs: &[Seg], xs: &[(Au, Au, Au)]) -> Au {
    segs.iter()
        .zip(xs)
        .map(|(s, x)| x.2 + s.trail)
        .max()
        .unwrap_or(Au::ZERO)
}
