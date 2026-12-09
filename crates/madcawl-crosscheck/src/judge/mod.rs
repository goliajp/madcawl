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
//! the first such paragraph on nothing is compared: in A no fragment from it on in tree order (of the
//! fragments it lies in, no right edge of one whose width its content decides and no bottom edge of one
//! whose height it does), and before it no top or bottom edge of a fragment lying below
//! its top on both sides and no bottom edge reaching below its top on both; in B and C no row below its
//! top. An image of `auto` width showing its alternative text, which sizes its box, is such a paragraph,
//! cut at the image's line. What the paragraph's width sizes moves too: when a fragment holding it whose
//! width its content decides moves sideways (a float or a table cell shrinking to fit), B and C stop at
//! that fragment's top instead. These are counted ([`Verdict::held_right`], [`Verdict::held_bottom`],
//! [`Verdict::beside_cut`], [`Verdict::raised_rows`], [`Cut::alt`]). A page fails a layer when anything
//! compared fails; otherwise it is excluded from that layer when an excluded paragraph cut it short, and
//! passes.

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
    /// A left out the right edge of a fragment holding the cut, whose width its content decides, that
    /// moves by more than the line allows
    pub held_right: bool,
    /// The same for the bottom edge of one whose height its content decides
    pub held_bottom: bool,
    /// A left out an edge below the cut's top, of a fragment before it, that moves by more than the line
    pub beside_cut: bool,
    /// B and C stopped above the cut, at the top of a box holding it that moves with it
    pub raised_rows: bool,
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
    let boxes = a::boxes(own, reference, cut.as_ref(), lines);
    let a = layer(boxes.failure, excluded);
    let same_size = own.width_px == reference.width_px && own.height_px == reference.height_px;
    let (top, raised_rows) = match &cut {
        Some(c) => a::first_row(own, reference, c, lines),
        None => (f32::INFINITY, false),
    };
    let rows = if top.is_finite() {
        ((top * own.scale).floor().max(0.0) as usize).min(own.height_px)
    } else {
        own.height_px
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
        held_right: boxes.held_right,
        held_bottom: boxes.held_bottom,
        beside_cut: boxes.beside,
        raised_rows,
        ratios,
    }
}

#[cfg(test)]
mod tests;
