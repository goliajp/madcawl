//! A display list as it lies in a list buffer of shared memory: what a
//! content process paints for a whole page and a compositor draws from,
//! scrolled, without asking the content process again. Everything is in
//! device pixels of the page at the list's scale, y down, so a scroll by
//! whole device pixels moves every entry by the same whole amount. All
//! fields are little-endian. The header:
//!
//! | offset | size | field |
//! |---|---|---|
//! | 0 | 4 | magic `MCDL` |
//! | 4 | 2 | version the writer speaks best |
//! | 6 | 2 | oldest version it still speaks |
//! | 8 | 4 | header length, 64 |
//! | 12 | 4 | entries |
//! | 16 | 4 | bytes of entries after the header |
//! | 20 | 4 | device pixels per CSS px, in hundredths |
//! | 24 | 4 | the page's width, device pixels |
//! | 28 | 4 | the page's height |
//! | 32 | 8 | generation: the commit sequence the list was written for |
//! | 40 | 4 | the canvas color, RGBA |
//! | 44 | 4 | glyphs over all glyph runs |
//! | 48 | 4 | the pane's atlas its glyphs are on, 0 or 1 ([`crate::atlas::PER_PANE`]) |
//!
//! Each entry is a head of 8 bytes, kind (u16), clip (u16) and the
//! length of its body (u32), then the body. A reader skips a kind it
//! does not know by its length, and reads only the fields it knows of a
//! longer body than it expects. Clip 0 clips nothing; clip `n` is the
//! `n`th `CLIP` entry before this one. Bodies:
//!
//! - `CLIP`: a rectangle (four f32: x, y, width, height), already inside
//!   the clip of its head, which names its parent
//! - `RECT`: a rectangle and a color (RGBA, sRGB, not premultiplied)
//! - `BORDER`: the border box, the four widths (f32, top, right, bottom,
//!   left), four colors and four line styles ([`line`], a byte each)
//! - `GLYPHS`: a color, a count (u32) and that many glyphs of
//!   [`GLYPH_LEN`] bytes: where the glyph's bitmap goes (i32 x, y of its
//!   top left), the atlas page (u16) and the bitmap's place on it (u16
//!   x, y, width, height), then two reserved bytes. The bitmaps are
//!   coverage only; the run's color is drawn through them

use crate::version::Range;

pub const MAGIC: [u8; 4] = *b"MCDL";
pub const HEADER_LEN: usize = 64;
/// The list versions this build speaks.
pub const RANGE: Range = Range::new(1, 1);
pub const ENTRY_HEAD: usize = 8;
pub const GLYPH_LEN: usize = 20;
/// The largest list buffer, header included.
pub const MAX_BYTES: u64 = 256 << 20;
/// Entries one list holds at most, kinds unknown to the reader included.
pub const MAX_ENTRIES: u32 = 1 << 18;
/// Glyphs over all runs, at most.
pub const MAX_GLYPHS: u32 = 1 << 21;
/// Clip entries, at most.
pub const MAX_CLIPS: u32 = 1 << 14;
/// The largest page side, device pixels: within it an f32 still places
/// an edge to an eighth of a pixel.
pub const MAX_EXTENT: u32 = 1 << 20;
/// How far past the page an entry may reach, device pixels: a glyph's
/// ink overhangs its box, and nothing larger than this is ever drawn.
pub const SLACK: f32 = 4096.0;

pub mod kind {
    pub const CLIP: u16 = 1;
    pub const RECT: u16 = 2;
    pub const BORDER: u16 = 3;
    pub const GLYPHS: u16 = 4;
}

/// A border side's line style.
pub mod line {
    pub const SOLID: u8 = 0;
    pub const DASHED: u8 = 1;
    pub const DOTTED: u8 = 2;
    pub const DOUBLE: u8 = 3;
    pub const GROOVE: u8 = 4;
    pub const RIDGE: u8 = 5;
    pub const INSET: u8 = 6;
    pub const OUTSET: u8 = 7;
    pub const COUNT: u8 = 8;
}

/// The least body of each kind this build knows.
pub fn body_len(kind: u16) -> Option<usize> {
    match kind {
        kind::CLIP => Some(16),
        kind::RECT => Some(20),
        kind::BORDER => Some(52),
        kind::GLYPHS => Some(8),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub rect: Rect,
    pub widths: [f32; 4],
    pub colors: [[u8; 4]; 4],
    pub lines: [u8; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Glyph {
    pub x: i32,
    pub y: i32,
    pub page: u16,
    pub ax: u16,
    pub ay: u16,
    pub w: u16,
    pub h: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub version: u32,
    pub entries: u32,
    pub body: u32,
    pub scale: u32,
    pub width: u32,
    pub height: u32,
    pub generation: u64,
    pub canvas: [u8; 4],
    pub glyphs: u32,
    /// Which of the pane's atlases the glyphs are on
    pub atlas: u32,
}

pub(crate) fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("four bytes"))
}

pub(crate) fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(b, at))
}

fn rgba_at(b: &[u8], at: usize) -> [u8; 4] {
    b[at..at + 4].try_into().expect("four bytes")
}

pub fn rect_at(b: &[u8], at: usize) -> Rect {
    Rect { x: f32_at(b, at), y: f32_at(b, at + 4), w: f32_at(b, at + 8), h: f32_at(b, at + 12) }
}

impl Header {
    pub fn write(&self, b: &mut [u8]) {
        let b = &mut b[..HEADER_LEN];
        b.fill(0);
        b[0..4].copy_from_slice(&MAGIC);
        b[4..6].copy_from_slice(&(self.version as u16).to_le_bytes());
        b[6..8].copy_from_slice(&(RANGE.min as u16).to_le_bytes());
        b[8..12].copy_from_slice(&(HEADER_LEN as u32).to_le_bytes());
        for (at, v) in [(12, self.entries), (16, self.body), (20, self.scale), (24, self.width), (28, self.height)] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        b[32..40].copy_from_slice(&self.generation.to_le_bytes());
        b[40..44].copy_from_slice(&self.canvas);
        b[44..48].copy_from_slice(&self.glyphs.to_le_bytes());
        b[48..52].copy_from_slice(&self.atlas.to_le_bytes());
    }

    /// The header's fields as they lie, unchecked; `check` checks them.
    pub(crate) fn raw(b: &[u8]) -> (Range, Header) {
        let theirs = Range { min: u16_at(b, 6).into(), cur: u16_at(b, 4).into() };
        let h = Header {
            version: theirs.cur,
            entries: u32_at(b, 12),
            body: u32_at(b, 16),
            scale: u32_at(b, 20),
            width: u32_at(b, 24),
            height: u32_at(b, 28),
            generation: u64::from_le_bytes(b[32..40].try_into().expect("eight bytes")),
            canvas: rgba_at(b, 40),
            glyphs: u32_at(b, 44),
            atlas: u32_at(b, 48),
        };
        (theirs, h)
    }
}

/// An entry as it lies: its kind, clip and body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Raw<'a> {
    pub kind: u16,
    pub clip: u16,
    pub body: &'a [u8],
}

/// The entries of a body, each cut to the length its head states. It
/// stops at the first head or body that reaches past the end, and
/// reports it as `Err` with its offset in the body.
pub struct Entries<'a> {
    rest: &'a [u8],
    at: usize,
}

impl<'a> Entries<'a> {
    pub fn new(body: &'a [u8]) -> Entries<'a> {
        Entries { rest: body, at: 0 }
    }
}

impl<'a> Iterator for Entries<'a> {
    type Item = Result<(usize, Raw<'a>), usize>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let at = self.at;
        if self.rest.len() < ENTRY_HEAD {
            self.rest = &[];
            return Some(Err(at));
        }
        let len = u32_at(self.rest, 4) as usize;
        let Some(body) = self.rest.get(ENTRY_HEAD..ENTRY_HEAD.saturating_add(len)) else {
            self.rest = &[];
            return Some(Err(at));
        };
        let raw = Raw { kind: u16_at(self.rest, 0), clip: u16_at(self.rest, 2), body };
        self.rest = &self.rest[ENTRY_HEAD + len..];
        self.at += ENTRY_HEAD + len;
        Some(Ok((at, raw)))
    }
}

impl Raw<'_> {
    pub fn rect(&self) -> Rect {
        rect_at(self.body, 0)
    }

    pub fn color(&self) -> [u8; 4] {
        rgba_at(self.body, 16)
    }

    pub fn border(&self) -> Border {
        let b = self.body;
        Border {
            rect: rect_at(b, 0),
            widths: [f32_at(b, 16), f32_at(b, 20), f32_at(b, 24), f32_at(b, 28)],
            colors: [rgba_at(b, 32), rgba_at(b, 36), rgba_at(b, 40), rgba_at(b, 44)],
            lines: rgba_at(b, 48),
        }
    }

    /// A glyph run's color and its glyphs' bytes, `count` of them.
    pub fn run(&self) -> ([u8; 4], u32, &[u8]) {
        (rgba_at(self.body, 0), u32_at(self.body, 4), &self.body[8..])
    }
}

/// Glyph `i` of a run's glyph bytes, `None` past their end.
pub fn glyph_at(g: &[u8], i: usize) -> Option<Glyph> {
    let g = g.get(i.checked_mul(GLYPH_LEN)?..)?.get(..GLYPH_LEN)?;
    let s = |k: usize| u16_at(g, 8 + 2 * k);
    Some(Glyph { x: u32_at(g, 0) as i32, y: u32_at(g, 4) as i32, page: s(0), ax: s(1), ay: s(2), w: s(3), h: s(4) })
}

/// The atlas the list at the start of `b` says its glyphs are on, as it
/// lies: `check` checks it.
pub fn atlas_of(b: &[u8]) -> Option<u32> {
    b.get(48..52).map(|v| u32_at(v, 0))
}

#[cfg(test)]
#[path = "dlist_tests.rs"]
mod tests;
