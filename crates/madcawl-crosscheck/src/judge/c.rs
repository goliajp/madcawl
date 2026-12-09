//! Layer C: the text coverage in the own side's glyph ink boxes.

use super::Lines;
use crate::model::{IRect, NONE, Page};

// a pixel near the boxes of two groups
const CONTESTED: u32 = NONE - 1;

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

/// Why C fails over the boxes that end in the top `rows` rows, if it does, and the ratio and own sum of
/// every box with coverage.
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
    let mut owner = vec![NONE; w * h];
    for (g, (_, bs)) in gs.iter().enumerate() {
        for r in bs {
            for y in r.y0..r.y1 {
                let row = y as usize * w;
                owner[row + r.x0 as usize..row + r.x1 as usize].fill(g as u32);
            }
        }
    }
    // the pixels near one group's boxes and no other's, where the reference's ink is taken to be its
    let mut near = vec![NONE; w * h];
    for (g, (_, bs)) in gs.iter().enumerate() {
        for r in bs {
            let r = r.widen(lines.shift + 1).within(w, h);
            for y in r.y0..r.y1 {
                let row = y as usize * w;
                for v in &mut near[row + r.x0 as usize..row + r.x1 as usize] {
                    *v = match *v {
                        NONE => g as u32,
                        k if k == g as u32 => k,
                        _ => CONTESTED,
                    };
                }
            }
        }
    }
    let (mut ratios, mut failure) = (Vec::new(), None);
    for (g, (bound, _)) in gs.iter().enumerate() {
        if bound.y1 as usize > rows {
            continue;
        }
        let (mut so, mut sr) = (0u64, 0u64);
        for y in bound.y0..bound.y1 {
            for x in bound.x0..bound.x1 {
                let i = y as usize * w + x as usize;
                if owner[i] == g as u32 {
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
        // where the reference's ink lies: near the box and no other
        let area = bound.widen(lines.shift + 1).within(w, h);
        let mut ink: Option<IRect> = None;
        for y in area.y0..area.y1 {
            for x in area.x0..area.x1 {
                let i = y as usize * w + x as usize;
                let mine = owner[i] == g as u32 || (owner[i] == NONE && near[i] == g as u32);
                if reference.text[i] > 0 && mine {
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
        if let Some(r) = ink {
            let off = [
                r.x0 - bound.x0,
                r.y0 - bound.y0,
                r.x1 - bound.x1,
                r.y1 - bound.y1,
            ];
            if off.iter().any(|d| d.abs() > lines.shift) {
                failure = Some(format!(
                    "ink at ({}, {})-({}, {}), the box at ({}, {})-({}, {})",
                    r.x0, r.y0, r.x1, r.y1, bound.x0, bound.y0, bound.x1, bound.y1
                ));
            }
        }
    }
    (failure, ratios)
}
