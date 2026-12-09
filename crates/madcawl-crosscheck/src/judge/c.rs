//! Layer C: the text coverage in the own side's glyph ink boxes.

use super::Lines;
use crate::model::{IRect, NONE, Page};

// the boxes that overlap one another, transitively, as one group each: (bounds, boxes)
pub(super) fn groups(boxes: &[IRect]) -> Vec<(IRect, Vec<IRect>)> {
    let mut parent: Vec<usize> = (0..boxes.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by_key(|&i| boxes[i].x0);
    for (k, &i) in order.iter().enumerate() {
        for &j in &order[k + 1..] {
            if boxes[j].x0 >= boxes[i].x1 {
                break;
            }
            if boxes[i].overlaps(&boxes[j]) {
                let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                parent[a.max(b)] = a.min(b);
            }
        }
    }
    let mut slot = vec![NONE as usize; boxes.len()];
    let mut out: Vec<(IRect, Vec<IRect>)> = Vec::new();
    for (i, b) in boxes.iter().enumerate() {
        let r = root(&mut parent, i);
        if slot[r] == NONE as usize {
            slot[r] = out.len();
            out.push((*b, Vec::new()));
        }
        let g = &mut out[slot[r]];
        g.0 = g.0.union(b);
        g.1.push(*b);
    }
    out
}

// whether device pixel (x, y) lies in one of `boxes`
fn inside(boxes: &[IRect], x: i32, y: i32) -> bool {
    boxes
        .iter()
        .any(|r| x >= r.x0 && x < r.x1 && y >= r.y0 && y < r.y1)
}

/// Why C fails over the boxes that end in the top `rows` rows, if it does, and the ratio and own sum of
/// every box with coverage. Each group is looked at over its own area, so nothing is held per page pixel.
pub(super) fn coverage(
    own: &Page,
    reference: &Page,
    rows: usize,
    lines: &Lines,
) -> (Option<String>, Vec<(f64, u64)>) {
    let (w, h) = (own.width_px, own.height_px);
    let boxes: Vec<IRect> = own
        .ink
        .iter()
        .map(|r| r.within(w, h))
        .filter(|r| !r.is_empty())
        .collect();
    let gs = groups(&boxes);
    let reach = lines.shift + 1;
    let (mut ratios, mut failure) = (Vec::new(), None);
    for (g, (bound, bs)) in gs.iter().enumerate() {
        if bound.y1 as usize > rows {
            continue;
        }
        let (mut so, mut sr) = (0u64, 0u64);
        for y in bound.y0..bound.y1 {
            for x in bound.x0..bound.x1 {
                if inside(bs, x, y) {
                    let i = y as usize * w + x as usize;
                    so += u64::from(own.text[i]);
                    sr += u64::from(reference.text[i]);
                }
            }
        }
        if so > 0 {
            ratios.push((so.abs_diff(sr) as f64 / so as f64, so));
        }
        if failure.is_some() {
            continue;
        }
        let allowed = (so as f64 * lines.ratio).max(lines.floor as f64);
        if so.abs_diff(sr) as f64 > allowed {
            failure = Some(format!(
                "coverage in {}x{} at ({}, {}): own {so} reference {sr}",
                bound.x1 - bound.x0,
                bound.y1 - bound.y0,
                bound.x0,
                bound.y0
            ));
            continue;
        }
        // the other groups' boxes that come near this one's area
        let area = bound.widen(reach).within(w, h);
        let others: Vec<IRect> = gs
            .iter()
            .enumerate()
            .filter(|&(k, (b, _))| k != g && b.widen(reach).overlaps(&area))
            .flat_map(|(_, (_, obs))| obs.iter().map(|r| r.widen(reach)))
            .collect();
        failure = placed(reference, w, *bound, bs, &others, lines.shift);
    }
    (failure, ratios)
}

/// Why the reference's ink for a group with boxes `bs` and bounds `bound` lies more than `shift` pixels
/// off them, if it does. Its ink is what it has in the boxes, and within `shift + 1` of them where no
/// other group's boxes (`others`, already widened by as much) reach: ink in a gap between two glyphs
/// belongs to neither.
fn placed(
    reference: &Page,
    w: usize,
    bound: IRect,
    bs: &[IRect],
    others: &[IRect],
    shift: i32,
) -> Option<String> {
    let area = bound.widen(shift + 1).within(w, reference.height_px);
    let near: Vec<IRect> = bs.iter().map(|r| r.widen(shift + 1)).collect();
    let mut ink: Option<IRect> = None;
    for y in area.y0..area.y1 {
        for x in area.x0..area.x1 {
            if reference.text[y as usize * w + x as usize] == 0 {
                continue;
            }
            let mine = inside(bs, x, y) || (inside(&near, x, y) && !inside(others, x, y));
            if mine {
                let p = IRect {
                    x0: x,
                    y0: y,
                    x1: x + 1,
                    y1: y + 1,
                };
                ink = Some(ink.map_or(p, |q| q.union(&p)));
            }
        }
    }
    let r = ink?;
    let off = [
        r.x0 - bound.x0,
        r.y0 - bound.y0,
        r.x1 - bound.x1,
        r.y1 - bound.y1,
    ];
    off.iter().any(|d| d.abs() > shift).then(|| {
        format!(
            "ink at ({}, {})-({}, {}), the box at ({}, {})-({}, {})",
            r.x0, r.y0, r.x1, r.y1, bound.x0, bound.y0, bound.x1, bound.y1
        )
    })
}
