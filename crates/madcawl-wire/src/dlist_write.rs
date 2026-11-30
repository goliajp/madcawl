//! Writing a display list into a list buffer. Entries past the buffer's
//! room or the caps are left out and counted, never half written.

use crate::dlist::{Border, ENTRY_HEAD, GLYPH_LEN, Glyph, HEADER_LEN, Header, MAX_CLIPS, MAX_ENTRIES, MAX_GLYPHS, RANGE, Rect, kind};

pub struct Writer<'a> {
    buf: &'a mut [u8],
    at: usize,
    entries: u32,
    glyphs: u32,
    clips: u32,
    /// The open glyph run: where its entry starts and its glyphs so far
    run: Option<(usize, u32)>,
    /// Entries and glyphs left out
    pub dropped: u64,
}

fn put_rect(b: &mut [u8], r: Rect) {
    for (i, v) in [r.x, r.y, r.w, r.h].into_iter().enumerate() {
        b[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
}

impl<'a> Writer<'a> {
    /// A writer over `buf`, which holds at least the header.
    pub fn new(buf: &'a mut [u8]) -> Writer<'a> {
        assert!(buf.len() >= HEADER_LEN);
        Writer { buf, at: HEADER_LEN, entries: 0, glyphs: 0, clips: 0, run: None, dropped: 0 }
    }

    /// Room for an entry of `body` bytes, under the entry cap.
    fn head(&mut self, k: u16, clip: u16, body: usize) -> Option<usize> {
        let end = self.at + ENTRY_HEAD + body;
        if end > self.buf.len() || self.entries >= MAX_ENTRIES {
            self.dropped += 1;
            return None;
        }
        let at = self.at;
        self.buf[at..at + 2].copy_from_slice(&k.to_le_bytes());
        self.buf[at + 2..at + 4].copy_from_slice(&clip.to_le_bytes());
        self.buf[at + 4..at + 8].copy_from_slice(&(body as u32).to_le_bytes());
        self.at = end;
        self.entries += 1;
        Some(at + ENTRY_HEAD)
    }

    /// A clip inside `parent` clipping to `r`, which the caller has
    /// already cut to the parent's; `parent` itself past the cap or the
    /// room.
    pub fn clip(&mut self, parent: u16, r: Rect) -> u16 {
        self.end_run();
        if self.clips >= MAX_CLIPS {
            return parent;
        }
        let Some(at) = self.head(kind::CLIP, parent, 16) else { return parent };
        put_rect(&mut self.buf[at..], r);
        self.clips += 1;
        self.clips as u16
    }

    pub fn rect(&mut self, clip: u16, r: Rect, color: [u8; 4]) {
        self.end_run();
        if let Some(at) = self.head(kind::RECT, clip, 20) {
            put_rect(&mut self.buf[at..], r);
            self.buf[at + 16..at + 20].copy_from_slice(&color);
        }
    }

    pub fn border(&mut self, clip: u16, b: &Border) {
        self.end_run();
        let Some(at) = self.head(kind::BORDER, clip, 52) else { return };
        let o = &mut self.buf[at..at + 52];
        put_rect(o, b.rect);
        for i in 0..4 {
            o[16 + i * 4..20 + i * 4].copy_from_slice(&b.widths[i].to_le_bytes());
            o[32 + i * 4..36 + i * 4].copy_from_slice(&b.colors[i]);
        }
        o[48..52].copy_from_slice(&b.lines);
    }

    /// Starts a glyph run in `color`; [`Writer::glyph`] adds to it until
    /// another entry or [`Writer::finish`] ends it.
    pub fn run(&mut self, clip: u16, color: [u8; 4]) {
        self.end_run();
        if let Some(at) = self.head(kind::GLYPHS, clip, 8) {
            self.buf[at..at + 4].copy_from_slice(&color);
            self.run = Some((at - ENTRY_HEAD, 0));
        }
    }

    pub fn glyph(&mut self, g: Glyph) {
        let Some((start, n)) = self.run else {
            self.dropped += 1;
            return;
        };
        if self.at + GLYPH_LEN > self.buf.len() || self.glyphs >= MAX_GLYPHS {
            self.dropped += 1;
            return;
        }
        let o = &mut self.buf[self.at..self.at + GLYPH_LEN];
        o[0..4].copy_from_slice(&g.x.to_le_bytes());
        o[4..8].copy_from_slice(&g.y.to_le_bytes());
        for (i, v) in [g.page, g.ax, g.ay, g.w, g.h, 0].into_iter().enumerate() {
            o[8 + i * 2..10 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        self.at += GLYPH_LEN;
        self.glyphs += 1;
        self.run = Some((start, n + 1));
    }

    fn end_run(&mut self) {
        let Some((start, n)) = self.run.take() else { return };
        if n == 0 {
            // an empty run is taken back
            self.at = start;
            self.entries -= 1;
            return;
        }
        let body = (8 + n as usize * GLYPH_LEN) as u32;
        self.buf[start + 4..start + 8].copy_from_slice(&body.to_le_bytes());
        self.buf[start + ENTRY_HEAD + 4..start + ENTRY_HEAD + 8].copy_from_slice(&n.to_le_bytes());
    }

    /// Ends the list, writes its header with the fields of `h` this
    /// writer does not count itself, and returns the header written.
    pub fn finish(mut self, h: Header) -> Header {
        self.end_run();
        let h = Header { version: RANGE.cur, entries: self.entries, body: (self.at - HEADER_LEN) as u32, glyphs: self.glyphs, ..h };
        h.write(self.buf);
        h
    }
}
