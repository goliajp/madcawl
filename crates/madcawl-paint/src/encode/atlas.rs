//! The content process's side of a pane's glyph atlas: which glyphs are
//! on which page where, and the free room left, packed in shelves. A
//! glyph is drawn into the atlas the first time a list needs it and
//! stays until the atlas is reset. When it is full, glyphs that do not
//! fit are left out of the list and the atlas says so; its owner resets
//! it only while no list the display end holds names it.

use std::collections::HashMap;

use madcawl_wire::atlas::Header;

use super::glyph::{self, Ink};
use crate::raster::cg::ffi::Ref;

/// The most glyphs remembered between resets.
pub const MAX_GLYPHS: usize = 1 << 17;
/// Shelf heights are rounded up to this many pixels.
const SHELF_STEP: u32 = 4;

/// A glyph at one size and scale, at one of `phases` positions across a
/// pixel.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) struct Key {
    pub face: u32,
    pub size: u32,
    pub scale: u32,
    pub glyph: u16,
    pub phase: u8,
    pub phases: u8,
}

/// Where a glyph's bitmap is in the atlas, and its ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub page: u16,
    pub ax: u16,
    pub ay: u16,
    pub ink: Ink,
}

struct Shelf {
    y: u32,
    h: u32,
    x: u32,
}

pub struct GlyphAtlas {
    head: Header,
    /// `None` for a glyph that draws nothing
    glyphs: HashMap<Key, Option<Slot>>,
    shelves: Vec<Vec<Shelf>>,
    next_y: Vec<u32>,
    /// A glyph did not fit since the last reset
    pub full: bool,
    /// Glyphs drawn into the atlas since it was made
    pub drawn: u64,
}

impl GlyphAtlas {
    /// The atlas a region with header `head` holds.
    pub fn new(head: Header) -> GlyphAtlas {
        let n = head.pages as usize;
        GlyphAtlas {
            head,
            glyphs: HashMap::new(),
            shelves: (0..n).map(|_| Vec::new()).collect(),
            next_y: vec![0; n],
            full: false,
            drawn: 0,
        }
    }

    pub fn header(&self) -> &Header {
        &self.head
    }

    /// Forgets every glyph: their room is free again.
    pub fn reset(&mut self) {
        self.glyphs.clear();
        self.shelves.iter_mut().for_each(Vec::clear);
        self.next_y.fill(0);
        self.full = false;
    }

    fn place(&mut self, w: u32, h: u32) -> Option<(u16, u16, u16)> {
        let side = self.head.side;
        let sh = h.div_ceil(SHELF_STEP) * SHELF_STEP;
        for (p, shelves) in self.shelves.iter_mut().enumerate() {
            if let Some(s) = shelves.iter_mut().find(|s| s.h == sh && s.x + w <= side) {
                s.x += w;
                return Some((p as u16, (s.x - w) as u16, s.y as u16));
            }
            let y = self.next_y[p];
            if y + sh <= side && w <= side {
                shelves.push(Shelf { y, h: sh, x: w });
                self.next_y[p] = y + sh;
                return Some((p as u16, 0, y as u16));
            }
        }
        None
    }

    /// The slot of `key`, drawing the glyph with `font` into `mem` (the
    /// atlas region) when it is not there yet: `None` when it does not
    /// fit, `Some(None)` for a glyph that draws nothing.
    pub(crate) fn slot(&mut self, font: Ref, key: Key, mem: &mut [u8]) -> Option<Option<Slot>> {
        if let Some(s) = self.glyphs.get(&key) {
            return Some(*s);
        }
        if self.glyphs.len() >= MAX_GLYPHS {
            self.full = true;
            return None;
        }
        let scale = f32::from_bits(key.scale);
        // the middle of the position's span: CoreGraphics rounds it down to the position itself
        let offset = (f64::from(key.phase) + 0.5) / f64::from(key.phases);
        let Some(ink) = glyph::ink(font, key.glyph, scale, offset, self.head.side) else {
            self.glyphs.insert(key, None);
            return Some(None);
        };
        let Some((page, ax, ay)) = self.place(ink.w, ink.h) else {
            self.full = true;
            return None;
        };
        let side = self.head.side as usize;
        let at = self.head.page_at(page.into()) + ay as usize * side + ax as usize;
        let end = at + (ink.h as usize - 1) * side + ink.w as usize;
        assert!(
            end <= mem.len(),
            "the atlas region is smaller than its header states"
        );
        // SAFETY: the rows from `at` lie in `mem`, checked above; the font is live for the call
        unsafe {
            glyph::draw(
                font,
                key.glyph,
                scale,
                offset,
                &ink,
                mem.as_mut_ptr().add(at),
                side,
            )
        };
        self.drawn += 1;
        let s = Slot { page, ax, ay, ink };
        self.glyphs.insert(key, Some(s));
        Some(Some(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelves_pack_by_height_and_spill_to_the_next_page() {
        let mut a = GlyphAtlas::new(Header::new(256, 2));
        assert_eq!(a.place(100, 10), Some((0, 0, 0)));
        assert_eq!(a.place(100, 9), Some((0, 100, 0)), "the same shelf height");
        assert_eq!(a.place(100, 12), Some((0, 0, 12)), "a new shelf below");
        assert_eq!(
            a.place(100, 10),
            Some((0, 100, 12)),
            "the first shelf is full, the second has room"
        );
        assert_eq!(
            a.place(10, 240),
            Some((1, 0, 0)),
            "no room left on the first page"
        );
        assert_eq!(a.place(10, 256), None);
        a.reset();
        assert_eq!(a.place(100, 10), Some((0, 0, 0)));
    }
}
