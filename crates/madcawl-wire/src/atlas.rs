//! A glyph atlas: shared memory the display end makes for one pane and
//! the content process fills with glyph bitmaps, 8-bit coverage, which
//! that pane's display lists point into. The header, little-endian:
//!
//! | offset | size | field |
//! |---|---|---|
//! | 0 | 4 | magic `MCAT` |
//! | 4 | 2 | version the writer speaks best |
//! | 6 | 2 | oldest version it still speaks |
//! | 8 | 4 | where the first page starts, [`PAGES_AT`] |
//! | 12 | 4 | format, [`COVERAGE8`] |
//! | 16 | 4 | a page's side, pixels; a row is that many bytes |
//! | 20 | 4 | pages |
//! | 24 | 8 | the region's size in bytes, header included |
//!
//! Page `i` starts at `PAGES_AT + i * side * side`. Both the first page
//! and every page after it start on a 16 KiB boundary when the side is a
//! multiple of 128, so a page can be a texture over the memory itself.
//!
//! A pane has [`PER_PANE`] atlases, and each list names the one its
//! glyphs are on. The display end draws only lists it holds, and holds
//! the list it shows until it shows another; while some held list names
//! an atlas, the content process only adds glyphs to that atlas's free
//! room and never moves or rewrites one already there. When the atlas it
//! adds to is full, it empties the other one, which no held list names,
//! and writes the list there. A display end that let go of a list it
//! still draws from may draw wrong glyphs, never anything worse: every
//! glyph lies on a page the atlas has.

use crate::shm::HeaderError;
use crate::version::{Outcome, Range};

pub const MAGIC: [u8; 4] = *b"MCAT";
pub const PAGES_AT: usize = 16384;
pub const RANGE: Range = Range::new(1, 1);
/// One byte a pixel: how much of it the glyph covers.
pub const COVERAGE8: u32 = 1;
pub const MIN_SIDE: u32 = 256;
pub const MAX_SIDE: u32 = 4096;
/// The most glyph bytes one pane's atlases hold together.
pub const MAX_PAGE_BYTES: u64 = 64 << 20;
/// Atlases a pane has.
pub const PER_PANE: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub version: u32,
    pub side: u32,
    pub pages: u32,
    pub size: u64,
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("four bytes"))
}

impl Header {
    pub fn new(side: u32, pages: u32) -> Header {
        Header { version: RANGE.cur, side, pages, size: Header::needed(side, pages) }
    }

    pub fn needed(side: u32, pages: u32) -> u64 {
        PAGES_AT as u64 + u64::from(side) * u64::from(side) * u64::from(pages)
    }

    /// Where page `i` starts.
    pub fn page_at(&self, i: u32) -> usize {
        PAGES_AT + self.side as usize * self.side as usize * i as usize
    }

    /// Whether a region of `side` and `pages` is within the bounds.
    pub fn fits(side: u32, pages: u32, size: u64) -> Result<(), HeaderError> {
        if !(MIN_SIDE..=MAX_SIDE).contains(&side) || !side.is_multiple_of(128) {
            return Err(HeaderError::Stride);
        }
        let bytes = u64::from(side) * u64::from(side) * u64::from(pages);
        if pages == 0 || bytes > MAX_PAGE_BYTES {
            return Err(HeaderError::Size);
        }
        match size >= Header::needed(side, pages) && size <= MAX_PAGE_BYTES + PAGES_AT as u64 {
            true => Ok(()),
            false => Err(HeaderError::Mapped),
        }
    }

    pub fn write(&self, b: &mut [u8]) {
        let b = &mut b[..32];
        b.fill(0);
        b[0..4].copy_from_slice(&MAGIC);
        b[4..6].copy_from_slice(&(self.version as u16).to_le_bytes());
        b[6..8].copy_from_slice(&(RANGE.min as u16).to_le_bytes());
        b[8..12].copy_from_slice(&(PAGES_AT as u32).to_le_bytes());
        b[12..16].copy_from_slice(&COVERAGE8.to_le_bytes());
        b[16..20].copy_from_slice(&self.side.to_le_bytes());
        b[20..24].copy_from_slice(&self.pages.to_le_bytes());
        b[24..32].copy_from_slice(&self.size.to_le_bytes());
    }

    /// The header at the start of `b`, a region `mapped` bytes long,
    /// checked against this build's range and the memory there is.
    pub fn read(b: &[u8], mapped: u64) -> Result<Header, HeaderError> {
        if b.len() < 32 {
            return Err(HeaderError::Short);
        }
        if b[0..4] != MAGIC {
            return Err(HeaderError::Magic);
        }
        let theirs = Range { min: u16::from_le_bytes([b[6], b[7]]).into(), cur: u16::from_le_bytes([b[4], b[5]]).into() };
        if theirs.min > theirs.cur {
            return Err(HeaderError::Version(Outcome::PeerTooNew(theirs)));
        }
        let version = match RANGE.negotiate(theirs) {
            Outcome::Agreed(v) => v,
            o => return Err(HeaderError::Version(o)),
        };
        if u32_at(b, 8) as usize != PAGES_AT {
            return Err(HeaderError::Length);
        }
        if u32_at(b, 12) != COVERAGE8 {
            return Err(HeaderError::Format);
        }
        let (side, pages) = (u32_at(b, 16), u32_at(b, 20));
        let size = u64::from_le_bytes(b[24..32].try_into().expect("eight bytes"));
        Header::fits(side, pages, size)?;
        if size > mapped {
            return Err(HeaderError::Mapped);
        }
        Ok(Header { version, side, pages, size })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_round_trips_and_pages_stay_aligned() {
        let h = Header::new(1024, 3);
        let mut b = vec![0u8; 64];
        h.write(&mut b);
        assert_eq!(Header::read(&b, h.size), Ok(h));
        assert_eq!(h.page_at(2), PAGES_AT + 2 * 1024 * 1024);
        assert!((0..3).all(|i| Header::new(384, 3).page_at(i).is_multiple_of(16384)));
    }

    #[test]
    fn every_bad_header_is_refused() {
        let h = Header::new(512, 2);
        let bad = |at: usize, v: &[u8]| {
            let mut b = vec![0u8; 64];
            h.write(&mut b);
            b[at..at + v.len()].copy_from_slice(v);
            Header::read(&b, h.size)
        };
        assert_eq!(Header::read(&[0; 8], 8), Err(HeaderError::Short));
        assert_eq!(bad(0, b"MCWS"), Err(HeaderError::Magic));
        assert!(matches!(bad(4, &[2, 0, 2, 0]), Err(HeaderError::Version(_))));
        assert_eq!(bad(8, &64u32.to_le_bytes()), Err(HeaderError::Length));
        assert_eq!(bad(12, &2u32.to_le_bytes()), Err(HeaderError::Format));
        assert_eq!(bad(16, &500u32.to_le_bytes()), Err(HeaderError::Stride), "not a multiple of 128");
        assert_eq!(bad(16, &8192u32.to_le_bytes()), Err(HeaderError::Stride));
        assert_eq!(bad(20, &0u32.to_le_bytes()), Err(HeaderError::Size));
        assert_eq!(bad(20, &1000u32.to_le_bytes()), Err(HeaderError::Size), "past the page byte cap");
        assert_eq!(bad(24, &100u64.to_le_bytes()), Err(HeaderError::Mapped));
        let mut b = vec![0u8; 64];
        h.write(&mut b);
        assert_eq!(Header::read(&b, h.size - 1), Err(HeaderError::Mapped), "more than is mapped");
    }
}
