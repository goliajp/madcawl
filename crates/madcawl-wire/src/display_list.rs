//! From version 4 of the display channel, a pane may be shown from
//! display lists instead of pixels. The display end asks for it with a
//! `SURFACE` whose `MODE` is [`LISTS`]: one or two list buffers (`LIST`,
//! their sizes in bytes) and two glyph atlases (`ATLAS` twice), their
//! descriptors with the frame in that order, and the viewport's size in
//! device pixels (`VIEW`). The content process writes the whole page's
//! list into a list buffer the display end is not reading, the glyphs
//! it needs into the atlas the list names first, and sends the same
//! `COMMIT` as for pixels, its `BUFFER` the list buffer's index and its
//! dirty rectangle the viewport. A display end agreed on version 3 never
//! sends this surface, and is drawn for in pixels as before.
//!
//! The display end holds the list it shows: it sends `RELEASED` for a
//! list once it shows a later one, not when it has copied it, because
//! a held list keeps the atlas it names from being emptied (see
//! [`crate::atlas`]). At rest it holds one list and nothing is sent
//! either way.

use crate::display::{Commit, CommitError, kind};
use crate::frame::Frame;
use crate::version::num32;
use crate::{Bad, MAX_SIDE, atlas, dlist, tag};

/// The first display channel version with list surfaces.
pub const SINCE: u32 = 4;
/// `MODE` of a pixel surface, which a frame without `MODE` is too.
pub const PIXELS: u32 = 1;
pub const LISTS: u32 = 2;
/// The least list buffer: a header and room for some entries.
pub const MIN_LIST: u64 = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListSurface {
    pub epoch: u64,
    /// Device pixels per CSS px, in hundredths
    pub scale: u32,
    /// The viewport, device pixels
    pub width: u32,
    pub height: u32,
    /// Each list buffer's size in bytes
    pub lists: Vec<u64>,
    /// Each atlas's size in bytes
    pub atlases: [u64; atlas::PER_PANE as usize],
}

/// The mode a `SURFACE` asks for.
pub fn mode_of(f: &Frame) -> Result<u32, Bad> {
    match f.field(tag::MODE) {
        None => Ok(PIXELS),
        Some(_) => num32(f, tag::MODE),
    }
}

impl ListSurface {
    pub fn frame(&self) -> Frame {
        let mut view = [0u8; 8];
        view[0..4].copy_from_slice(&self.width.to_le_bytes());
        view[4..8].copy_from_slice(&self.height.to_le_bytes());
        let f = Frame::new(kind::SURFACE)
            .num(tag::EPOCH, self.epoch)
            .num(tag::SCALE, self.scale.into())
            .num(tag::MODE, LISTS.into())
            .bytes(tag::VIEW, &view);
        let f = self.lists.iter().fold(f, |f, b| f.num(tag::LIST, *b));
        self.atlases.iter().fold(f, |f, a| f.num(tag::ATLAS, *a))
    }

    /// The list surface `f` states, which came with `fds` descriptors:
    /// one a list buffer, then the atlases'.
    pub fn from_frame(f: &Frame, fds: usize) -> Result<ListSurface, Bad> {
        if f.kind != kind::SURFACE {
            return Err(Bad::Kind(f.kind));
        }
        if mode_of(f)? != LISTS {
            return Err(Bad::Value(tag::MODE));
        }
        let epoch = f.get_num(tag::EPOCH).ok_or(Bad::Missing(tag::EPOCH))?;
        let scale = num32(f, tag::SCALE)?;
        if !crate::host::SCALE_RANGE.contains(&scale) {
            return Err(Bad::Value(tag::SCALE));
        }
        let view = f.field(tag::VIEW).ok_or(Bad::Missing(tag::VIEW))?;
        let view: &[u8; 8] = view.try_into().map_err(|_| Bad::Value(tag::VIEW))?;
        let (width, height) = (u32::from_le_bytes(view[0..4].try_into().expect("four")), u32::from_le_bytes(view[4..8].try_into().expect("four")));
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(Bad::Value(tag::VIEW));
        }
        let lists = f.fields_of(tag::LIST).map(|_| ()).count();
        if lists == 0 {
            return Err(Bad::Missing(tag::LIST));
        }
        if lists > crate::display::MAX_BUFFERS {
            return Err(Bad::Value(tag::LIST));
        }
        let mut sizes = Vec::with_capacity(lists);
        for b in f.fields_of(tag::LIST) {
            let n = crate::frame::leb(b).ok_or(Bad::Value(tag::LIST))?;
            if !(MIN_LIST..=dlist::MAX_BYTES).contains(&n) {
                return Err(Bad::Value(tag::LIST));
            }
            sizes.push(n);
        }
        let mut atlases = [0u64; atlas::PER_PANE as usize];
        if f.fields_of(tag::ATLAS).map(|_| ()).count() != atlases.len() {
            return Err(Bad::Value(tag::ATLAS));
        }
        let least = atlas::Header::needed(atlas::MIN_SIDE, 1);
        let mut glyph_bytes = 0u64;
        for (a, b) in atlases.iter_mut().zip(f.fields_of(tag::ATLAS)) {
            *a = crate::frame::leb(b).ok_or(Bad::Value(tag::ATLAS))?;
            if !(least..=atlas::MAX_PAGE_BYTES + atlas::PAGES_AT as u64).contains(a) {
                return Err(Bad::Value(tag::ATLAS));
            }
            glyph_bytes += *a - atlas::PAGES_AT as u64;
        }
        // the cap is the pane's, over both atlases
        if glyph_bytes > atlas::MAX_PAGE_BYTES {
            return Err(Bad::Value(tag::ATLAS));
        }
        if fds != lists + atlases.len() {
            return Err(Bad::Fds);
        }
        Ok(ListSurface { epoch, scale, width, height, lists: sizes, atlases })
    }

    /// Whether the display end may draw the list commit `c` names, as
    /// `Commit::check` asks of a pixel commit.
    pub fn check(&self, c: &Commit, last: u64, reading: Option<u32>) -> Result<(), CommitError> {
        if c.epoch != self.epoch {
            return Err(CommitError::Epoch);
        }
        if c.seq <= last {
            return Err(CommitError::Seq);
        }
        if c.buffer as usize >= self.lists.len() {
            return Err(CommitError::NoBuffer);
        }
        if reading == Some(c.buffer) {
            return Err(CommitError::Busy);
        }
        let d = c.dirty;
        let inside = |at: u32, len: u32, max: u32| len > 0 && at.checked_add(len).is_some_and(|end| end <= max);
        if !inside(d.x, d.w, self.width) || !inside(d.y, d.h, self.height) {
            return Err(CommitError::Dirty);
        }
        if [c.doc_width, c.doc_height, c.scroll_x, c.scroll_y].into_iter().any(|v| v > crate::display::MAX_DOC) {
            return Err(CommitError::Doc);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::PxRect;

    fn surface() -> ListSurface {
        let a = atlas::Header::needed(1024, 4);
        ListSurface { epoch: 4, scale: 200, width: 800, height: 600, lists: vec![1 << 20, 1 << 20], atlases: [a, a] }
    }

    fn trip(f: &Frame) -> Frame {
        let mut b = Vec::new();
        f.encode(&mut b);
        Frame::decode(&b).unwrap().0
    }

    #[test]
    fn a_list_surface_round_trips_and_a_pixel_one_is_not_one() {
        let s = surface();
        assert_eq!(mode_of(&trip(&s.frame())), Ok(LISTS));
        assert_eq!(ListSurface::from_frame(&trip(&s.frame()), 4), Ok(s.clone()));
        assert_eq!(ListSurface::from_frame(&s.frame(), 3), Err(Bad::Fds));
        let pixels = Frame::new(kind::SURFACE).num(tag::EPOCH, 1);
        assert_eq!(mode_of(&pixels), Ok(PIXELS));
        assert_eq!(ListSurface::from_frame(&pixels, 1), Err(Bad::Value(tag::MODE)));
    }

    #[test]
    fn every_bad_list_surface_is_refused() {
        let bad = |s: ListSurface| ListSurface::from_frame(&s.frame(), s.lists.len() + 2);
        assert_eq!(bad(ListSurface { scale: 10, ..surface() }), Err(Bad::Value(tag::SCALE)));
        assert_eq!(bad(ListSurface { width: 0, ..surface() }), Err(Bad::Value(tag::VIEW)));
        assert_eq!(bad(ListSurface { height: MAX_SIDE + 1, ..surface() }), Err(Bad::Value(tag::VIEW)));
        assert_eq!(bad(ListSurface { lists: vec![], ..surface() }), Err(Bad::Missing(tag::LIST)));
        assert_eq!(bad(ListSurface { lists: vec![MIN_LIST; 3], ..surface() }), Err(Bad::Value(tag::LIST)));
        assert_eq!(bad(ListSurface { lists: vec![100], ..surface() }), Err(Bad::Value(tag::LIST)));
        assert_eq!(bad(ListSurface { lists: vec![dlist::MAX_BYTES + 1], ..surface() }), Err(Bad::Value(tag::LIST)));
        let a = surface().atlases[0];
        assert_eq!(bad(ListSurface { atlases: [10, a], ..surface() }), Err(Bad::Value(tag::ATLAS)));
        assert_eq!(bad(ListSurface { atlases: [a, 1 << 40], ..surface() }), Err(Bad::Value(tag::ATLAS)));
        let big = atlas::Header::needed(4096, 3);
        assert_eq!(bad(ListSurface { atlases: [big, big], ..surface() }), Err(Bad::Value(tag::ATLAS)), "past the pane's cap together");
        let one = Frame::new(kind::SURFACE).num(tag::EPOCH, 4).num(tag::SCALE, 200).num(tag::MODE, LISTS.into()).bytes(tag::VIEW, &[0, 1, 0, 0, 0, 1, 0, 0]);
        let one = one.num(tag::LIST, 1 << 20).num(tag::ATLAS, a);
        assert_eq!(ListSurface::from_frame(&one, 2), Err(Bad::Value(tag::ATLAS)), "one atlas");
    }

    #[test]
    fn a_list_commit_is_checked_against_its_surface() {
        let s = surface();
        let c = Commit { epoch: 4, seq: 2, buffer: 1, dirty: PxRect { x: 0, y: 0, w: 800, h: 600 }, doc_width: 400, doc_height: 9000, scroll_x: 0, scroll_y: 10 };
        assert_eq!(s.check(&c, 1, Some(0)), Ok(()));
        assert_eq!(s.check(&Commit { epoch: 3, ..c }, 1, None), Err(CommitError::Epoch));
        assert_eq!(s.check(&c, 2, None), Err(CommitError::Seq));
        assert_eq!(s.check(&Commit { buffer: 2, ..c }, 1, None), Err(CommitError::NoBuffer));
        assert_eq!(s.check(&c, 1, Some(1)), Err(CommitError::Busy));
        assert_eq!(s.check(&Commit { dirty: PxRect { x: 1, y: 0, w: 800, h: 600 }, ..c }, 1, None), Err(CommitError::Dirty));
        assert_eq!(s.check(&Commit { doc_height: u32::MAX, ..c }, 1, None), Err(CommitError::Doc));
    }
}
