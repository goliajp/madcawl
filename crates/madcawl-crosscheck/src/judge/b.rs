//! Layer B: the pixels of everything that is not a glyph.

use super::Lines;
use crate::model::Page;

/// Which pixels of the top `rows` rows B compares: inside some item's widened bounds (either side's), and
/// not near a glyph (the own side's ink boxes widened by a pixel, and every pixel within one of where
/// either side's text image has coverage).
pub(super) fn mask(own: &Page, reference: &Page, rows: usize) -> Vec<bool> {
    let (w, h) = (own.width_px, rows.min(own.height_px));
    let mut m = vec![false; w * h];
    let set = |m: &mut Vec<bool>, r: &crate::model::IRect, v: bool| {
        let r = r.within(w, h);
        for y in r.y0..r.y1 {
            let row = y as usize * w;
            m[row + r.x0 as usize..row + r.x1.max(r.x0) as usize].fill(v);
        }
    };
    for r in own.nontext.iter().chain(&reference.nontext) {
        set(&mut m, r, true);
    }
    for r in &own.ink {
        set(&mut m, &r.widen(1), false);
    }
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if own.text[i] == 0 && reference.text[i] == 0 {
                continue;
            }
            let near = crate::model::IRect {
                x0: x as i32 - 1,
                y0: y as i32 - 1,
                x1: x as i32 + 2,
                y1: y as i32 + 2,
            };
            set(&mut m, &near, false);
        }
    }
    m
}

/// Why B fails over the top `rows` rows, if it does.
pub(super) fn pixels(own: &Page, reference: &Page, rows: usize, lines: &Lines) -> Option<String> {
    let m = mask(own, reference, rows);
    let (mut compared, mut differ, mut first) = (0u64, 0u64, None);
    for (i, _) in m.iter().enumerate().filter(|(_, on)| **on) {
        compared += 1;
        let (p, q) = (
            &own.bitmap[i * 4..i * 4 + 4],
            &reference.bitmap[i * 4..i * 4 + 4],
        );
        let d = p
            .iter()
            .zip(q)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        if d > lines.step {
            differ += 1;
            first.get_or_insert((i, d));
        }
    }
    let allowed = compared as f64 * lines.share;
    (differ as f64 > allowed).then(|| {
        let (i, d) = first.unwrap_or((0, 0));
        format!(
            "{differ} of {compared} pixels differ by more than {}; the first at ({}, {}) by {d}",
            lines.step,
            i % own.width_px,
            i / own.width_px
        )
    })
}
