//! Two dumps of one page, the own implementation's and the reference's (CoreText and CoreGraphics), judged
//! layer by layer:
//!
//! - **A, box geometry**: every fragment's border box and the page height agree to within a CSS px on each
//!   edge, up to the first paragraph whose lines break differently or that is excluded (see below);
//! - **B, pixels that are not glyphs**: inside the bounds of every item that is not a glyph run, widened
//!   by a device pixel, and outside every glyph's ink box widened by one (and every pixel either side's
//!   text image covers, widened by one), at most a share of the pixels differ by more than a step in any
//!   channel;
//! - **C, text coverage**: in each of the own side's glyph ink boxes, boxes that overlap taken together,
//!   the coverage sums differ by at most a share of the own sum or a fixed amount, whichever is larger, and
//!   the reference's ink there lies within a device pixel of the box.
//!
//! A paragraph whose two sides do not use the same faces and glyph ids is excluded. A layout change at an
//! excluded paragraph, or at one that breaks into lines differently, moves everything after it, so from
//! the first such paragraph on nothing is compared: in A no fragment from it on in tree order (the
//! fragments it lies in only by their position), in B and C no row below its top. A page fails a layer
//! when anything compared fails; otherwise it is excluded from that layer when an excluded paragraph cut it
//! short, and passes.

mod a;
mod b;
mod c;

use crate::model::Page;

pub use a::{Cut, cut};

/// The limits a layer allows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lines {
    /// A: CSS px each edge may move
    pub edge: f32,
    /// B: the channel difference a pixel may have and still count as the same
    pub step: u8,
    /// B: the share of the compared pixels that may differ by more
    pub share: f64,
    /// C: the share of the own coverage sum the sums may differ by
    pub ratio: f64,
    /// C: the coverage the sums may differ by when that is more than the share
    pub floor: u64,
    /// C: device pixels the reference's ink may lie outside the box on any side
    pub shift: i32,
}

impl Default for Lines {
    fn default() -> Self {
        Lines {
            edge: 1.0,
            step: 2,
            share: 0.005,
            ratio: 0.08,
            floor: 64,
            shift: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    Excluded,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Fail => "fail",
            Status::Excluded => "excluded",
        }
    }
}

/// One layer's verdict and, for a failure, what failed first.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub status: Status,
    pub why: String,
}

/// The verdict on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub a: Layer,
    pub b: Layer,
    pub c: Layer,
    /// Where comparing stopped, if it did
    pub cut: Option<Cut>,
    /// For each C box with own coverage, |own sum - reference sum| / own sum, and the own sum
    pub ratios: Vec<(f64, u64)>,
}

fn layer(failure: Option<String>, excluded: bool) -> Layer {
    match failure {
        Some(why) => Layer {
            status: Status::Fail,
            why,
        },
        None => Layer {
            status: if excluded {
                Status::Excluded
            } else {
                Status::Pass
            },
            why: String::new(),
        },
    }
}

/// Judges the page `own` against `reference` under `lines`.
pub fn judge(own: &Page, reference: &Page, lines: &Lines) -> Verdict {
    let cut = cut(own, reference);
    let excluded = cut.as_ref().is_some_and(|c| c.excluded.is_some());
    let a = layer(a::boxes(own, reference, cut.as_ref(), lines), excluded);
    let same_size = own.width_px == reference.width_px && own.height_px == reference.height_px;
    let rows = match &cut {
        Some(c) => ((c.y * own.scale).floor().max(0.0) as usize).min(own.height_px),
        None => own.height_px,
    };
    let (b, c, ratios) = if same_size {
        let (c_fail, ratios) = c::coverage(own, reference, rows, lines);
        (
            layer(b::pixels(own, reference, rows, lines), excluded),
            layer(c_fail, excluded),
            ratios,
        )
    } else {
        let why = format!(
            "sizes {}x{} and {}x{}",
            own.width_px, own.height_px, reference.width_px, reference.height_px
        );
        (
            layer(Some(why.clone()), false),
            layer(Some(why), false),
            Vec::new(),
        )
    };
    Verdict {
        a,
        b,
        c,
        cut,
        ratios,
    }
}

#[cfg(test)]
mod tests;
