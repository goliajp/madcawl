//! Taking a surface of either kind, and a pane drawn from display lists.
//!
//! From version 4 of the display channel the display end gives list
//! buffers and two glyph atlases instead of pixel buffers, and each
//! drawing writes the whole page's list (not only the viewport) into a
//! free list buffer, every glyph it points at drawn into an atlas first,
//! so the display end can scroll it without asking again.
//!
//! The display end holds the list it shows. Glyphs are added to the
//! current atlas's free room, where a held list may be reading; when it
//! is full, the other atlas is emptied and the list written there, as
//! long as no held list names it, and that atlas becomes the current
//! one. A list held on the other atlas while the display end shows a
//! later one breaks the protocol (it lets go of the older list when it
//! shows the newer); the list then leaves the glyphs that did not fit
//! out and the pane is drawn once more when that list is let go. A list
//! written into an emptied atlas is never drawn again for glyphs left
//! out: they cannot fit. So a drawing owes at most one more, and a pane
//! at rest sends nothing.

use std::os::fd::{AsFd as _, OwnedFd};

use madcawl_layout::Layout;
use madcawl_paint::encode::{Encoded, Encoder, GlyphAtlas, Page as ListPage};
use madcawl_wire::atlas;
use madcawl_wire::Frame;
use madcawl_wire::display::{Commit, MAX_BUFFERS, PxRect, Surface};
use madcawl_wire::display_list::{self, ListSurface};
use madcawl_wire::os::Mapping;

use super::Channel;
use crate::serve::page::Page;

pub(crate) struct Lists {
    surface: ListSurface,
    maps: Vec<Mapping>,
    /// Each atlas's memory and the encoder that knows what is on it
    atlases: Vec<(Mapping, Encoder)>,
    /// The atlas glyphs are added to
    current: usize,
    /// The atlas the list in each buffer names
    on: [usize; MAX_BUFFERS],
}

impl Lists {
    /// The list surface `f` states, its buffers and atlases mapped once
    /// their sizes, and the atlases' headers, are found to be what it
    /// says.
    pub(super) fn take(f: &Frame, fds: &[OwnedFd]) -> Result<Lists, String> {
        let s = ListSurface::from_frame(f, fds.len()).map_err(|e| e.to_string())?;
        let mut maps = Vec::with_capacity(s.lists.len());
        for (i, (fd, bytes)) in fds.iter().zip(&s.lists).enumerate() {
            maps.push(Mapping::map(fd.as_fd(), *bytes).map_err(|e| format!("list buffer {i}: {e}"))?);
        }
        let mut atlases = Vec::with_capacity(s.atlases.len());
        for (i, (fd, bytes)) in fds[s.lists.len()..].iter().zip(s.atlases).enumerate() {
            let m = Mapping::map(fd.as_fd(), bytes).map_err(|e| format!("atlas {i}: {e}"))?;
            let head = atlas::Header::read(m.bytes(), m.len() as u64).map_err(|e| format!("atlas {i}: {e}"))?;
            if head.size != bytes {
                return Err(format!("atlas {i} states {} bytes, the surface {bytes}", head.size));
            }
            atlases.push((m, Encoder::new(GlyphAtlas::new(head))));
        }
        Ok(Lists { surface: s, maps, atlases, current: 0, on: [0; MAX_BUFFERS] })
    }

    pub(super) fn epoch(&self) -> u64 {
        self.surface.epoch
    }

    /// Writes `page`'s list into buffer `i`, its glyphs into atlas `a`.
    fn encode(&mut self, page: &mut Page, i: usize, a: usize, generation: u64) -> (Encoded, u32, u32) {
        let scale = self.surface.scale as f32 / 100.0;
        let (mem, enc) = &mut self.atlases[a];
        self.on[i] = a;
        page.paint_list(scale, (generation, a as u32), enc, mem.bytes_mut(), self.maps[i].bytes_mut())
    }

    /// Writes `page`'s list into buffer `i` while the buffers `held` are
    /// held: into the current atlas, or into the other one emptied when
    /// the current one is full and no held list names the other. What it
    /// came to, and whether glyphs were left out that a later drawing
    /// can add.
    fn write(&mut self, page: &mut Page, i: usize, held: &[Option<u64>], generation: u64) -> ((Encoded, u32, u32), bool) {
        let drawn = self.encode(page, i, self.current, generation);
        if drawn.0.missing == 0 {
            return (drawn, false);
        }
        let other = 1 - self.current;
        let named = |a: usize| held.iter().zip(&self.on).any(|(h, &on)| h.is_some() && on == a);
        if named(other) {
            return (drawn, true);
        }
        self.atlases[other].1.reset_atlas();
        self.current = other;
        (self.encode(page, i, other, generation), false)
    }
}

impl Channel {
    /// Takes a new surface: its buffers mapped once their headers are
    /// found to be what the frame states. The old one goes, and nothing
    /// it held is waited on.
    pub(super) fn surface(&mut self, f: &Frame) -> Result<(), String> {
        let fds = std::mem::take(&mut self.fds);
        let last = self.surface.as_ref().map(|(s, _)| s.epoch).max(self.lists.as_ref().map(Lists::epoch));
        if display_list::mode_of(f).map_err(|e| e.to_string())? == display_list::LISTS && self.version >= display_list::SINCE {
            let l = Lists::take(f, &fds)?;
            if last.is_some_and(|e| l.epoch() <= e) {
                return Err(format!("surface epoch {} after {last:?}", l.epoch()));
            }
            (self.surface, self.lists) = (None, Some(l));
            self.held = [None; MAX_BUFFERS];
            self.owed = true;
            return Ok(());
        }
        let s = Surface::from_frame(f, fds.len()).map_err(|e| e.to_string())?;
        if last.is_some_and(|e| s.epoch <= e) {
            return Err(format!("surface epoch {} after {last:?}", s.epoch));
        }
        self.lists = None;
        let mut maps = Vec::with_capacity(fds.len());
        for (i, fd) in fds.iter().enumerate() {
            let m = Mapping::map(fd.as_fd(), s.buffers[i].bytes).map_err(|e| format!("buffer {i}: {e}"))?;
            s.check_header(i, m.bytes(), m.len() as u64).map_err(|e| format!("buffer {i}: {e}"))?;
            maps.push(m);
        }
        self.surface = Some((s, maps));
        self.held = [None; MAX_BUFFERS];
        self.owed = true;
        Ok(())
    }

    /// Writes `page`'s list into a free list buffer and commits it, when
    /// a drawing is owed and a buffer is free.
    pub(super) fn draw_list(&mut self, page: &mut Page) -> Result<(), String> {
        let Some(l) = &mut self.lists else { return Ok(()) };
        let Some(i) = (0..l.maps.len()).find(|&i| self.held[i].is_none()) else { return Ok(()) };
        if !self.owed || self.hidden {
            return Ok(());
        }
        let scale = l.surface.scale as f32 / 100.0;
        page.fit((l.surface.width as f32 / scale, l.surface.height as f32 / scale));
        let seq = self.seq + 1;
        let ((e, doc_width, doc_height), again) = l.write(page, i, &self.held, seq);
        if e.dropped > 0 || e.missing > 0 {
            eprintln!("madcawl-shell: a pane list left out {} entries and {} glyphs", e.dropped, e.missing);
        }
        let (w, h, epoch) = (l.surface.width, l.surface.height, l.surface.epoch);
        let (scroll_x, scroll_y) = page.scrolled();
        self.seq = seq;
        self.held[i] = Some(seq);
        self.owed = again;
        let dirty = PxRect { x: 0, y: 0, w, h };
        let mut f = Commit { epoch, seq, buffer: i as u32, dirty, doc_width, doc_height, scroll_x, scroll_y }.frame_for(self.version);
        // the display end opens the page again at this address when its
        // content process ends
        if page.url != self.sent_url {
            f = f.str(madcawl_wire::tag::URL, madcawl_wire::input::clip(&page.url, madcawl_wire::input::MAX_URL));
            self.sent_url.clone_from(&page.url);
        }
        self.send(&f)
    }
}

impl Page {
    /// Lays out and paints the whole document and writes its list for
    /// `scale`, the commit `generation` and the pane's atlas `atlas`; the
    /// document's size, CSS px.
    pub(crate) fn paint_list(&mut self, scale: f32, (generation, atlas_index): (u64, u32), enc: &mut Encoder, atlas: &mut [u8], out: &mut [u8]) -> (Encoded, u32, u32) {
        let bottom = self.geometry().bottom().max(self.height);
        let mut layout = Layout::new(&self.doc.dom, &self.doc.styles, self.width, self.height);
        layout.fragments();
        let list = madcawl_paint::paint(&mut layout, &self.doc.dom, &self.doc.styles, None);
        let at = ListPage { scale, size: (self.width, bottom), generation, atlas: atlas_index };
        let e = enc.encode(&list, &mut layout.shaper().fonts, at, atlas, out);
        (e, self.width.ceil() as u32, bottom.ceil() as u32)
    }
}
