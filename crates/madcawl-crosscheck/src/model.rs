//! What a dump of one page holds: its fragments, the identity of its paragraphs' glyphs, and its pixels.

/// No node, paragraph or segment.
pub const NONE: u32 = u32::MAX;

/// [`Rec::fit`]: its width follows what it holds (a float, an inline block, a table or a cell, an
/// absolutely positioned box or a flex or grid item of `auto` width, or a box filling one of these)
pub const WIDTH_BY_CONTENT: u8 = 1;
/// [`Rec::fit`]: its height follows what it holds (`auto`, and not set by both insets)
pub const HEIGHT_BY_CONTENT: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Box,
    Line,
    Text,
}

/// One fragment, in the order the fragment tree is walked (parents first).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rec {
    pub kind: Kind,
    /// How many fragments it lies in
    pub depth: u16,
    /// The node's slot index; [`NONE`] for line boxes and anonymous boxes
    pub node: u32,
    /// The paragraph (inline formatting context) a line or text run belongs to, or, for an image box
    /// showing alternative text, the box's own (its text sizes it), else [`NONE`]
    pub para: u32,
    /// A text run's segments of its node's text: the first and how many
    pub segs: (u32, u32),
    /// Its border box on the page, CSS px: x, y, width, height
    pub rect: [f32; 4],
    /// Which of its sizes what it holds decides: [`WIDTH_BY_CONTENT`], [`HEIGHT_BY_CONTENT`]
    pub fit: u8,
}

/// The glyphs of one paragraph: the PostScript names of the faces, in the order first used, and a hash of
/// the (face, glyph id) sequence.
#[derive(Clone, Debug, PartialEq)]
pub struct Para {
    pub id: u32,
    pub faces: String,
    pub glyphs: u64,
}

/// A rectangle of device pixels, `x0..x1` by `y0..y1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl IRect {
    pub fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    pub fn overlaps(&self, o: &IRect) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }

    pub fn widen(&self, d: i32) -> IRect {
        IRect {
            x0: self.x0 - d,
            y0: self.y0 - d,
            x1: self.x1 + d,
            y1: self.y1 + d,
        }
    }

    /// The part inside `0..w` by `0..h`.
    pub fn within(&self, w: usize, h: usize) -> IRect {
        IRect {
            x0: self.x0.clamp(0, w as i32),
            y0: self.y0.clamp(0, h as i32),
            x1: self.x1.clamp(0, w as i32),
            y1: self.y1.clamp(0, h as i32),
        }
    }

    pub fn union(&self, o: &IRect) -> IRect {
        IRect {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }
}

/// One page as one implementation laid it out and painted it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    /// Why the page could not be dumped; nothing else is filled then
    pub error: Option<String>,
    pub scale: f32,
    /// The page's height, CSS px: the bottom of the root fragment's overflow
    pub height: f32,
    pub recs: Vec<Rec>,
    pub paras: Vec<Para>,
    /// The ink box of every glyph drawn, device px, clipped as it is drawn; only the own build finds them
    pub ink: Vec<IRect>,
    /// The bounds of every item that is not a glyph run, device px, widened by one pixel
    pub nontext: Vec<IRect>,
    pub width_px: usize,
    pub height_px: usize,
    /// The painted page, premultiplied BGRA
    pub bitmap: Vec<u8>,
    /// The glyphs alone, opaque black on nothing: the coverage, a byte a pixel
    pub text: Vec<u8>,
}
