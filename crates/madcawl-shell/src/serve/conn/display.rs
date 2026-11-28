//! A content process's end of a display channel. The display end sends
//! `SURFACE` with its shared-memory buffers; this side checks each
//! buffer's header against the frame, draws the pane page's viewport
//! into a buffer the display end is not reading, sets the buffer's
//! generation and sends `COMMIT`. It draws when a surface comes, after
//! a request or the person's input that may have changed the page, and
//! when a buffer comes back while a drawing is owed; nothing else wakes
//! it, so an idle pane costs nothing. A hidden pane is not drawn until
//! it is shown again. The viewport is the surface's size over its scale,
//! so a pane made larger or smaller sends a new surface and nothing else.
//!
//! The display end is checked as any peer is: a frame that breaks the
//! protocol closes the channel, and the page goes on without it.

use std::os::fd::{AsFd as _, AsRawFd as _, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;

use madcawl_layout::Layout;
use madcawl_paint::{Canvas, Raster, RectF};
use madcawl_wire::display::{self, Commit, MAX_BUFFERS, PxRect, Surface, kind};
use madcawl_wire::os::{self, Mapping};
use madcawl_wire::shm::HEADER_LEN;
use madcawl_wire::{Frame, FrameError, Hello, MAX_FRAME, Outcome};

use super::Conn;
use super::display_input::{Nav, Press};
use crate::serve::activation;
use crate::serve::page::Page;
use crate::serve::wire::Got;

pub(crate) struct Channel {
    s: UnixStream,
    buf: Vec<u8>,
    fds: Vec<OwnedFd>,
    /// The version agreed in the hello, 0 before it
    version: u32,
    surface: Option<(Surface, Vec<Mapping>)>,
    /// The commit each buffer holds until the display end releases it
    held: [Option<u64>; MAX_BUFFERS],
    seq: u64,
    pub(super) owed: bool,
    hidden: bool,
    /// The input frames of the last read, for the page: at most what one
    /// read's chunk holds
    pub(super) input: Vec<Frame>,
    pub(super) press: Press,
    pub(super) nav: Nav,
}

impl Channel {
    pub fn new(fd: OwnedFd) -> Channel {
        let s = UnixStream::from(fd);
        Channel {
            s,
            buf: Vec::new(),
            fds: Vec::new(),
            version: 0,
            surface: None,
            held: [None; MAX_BUFFERS],
            seq: 0,
            owed: false,
            hidden: false,
            input: Vec::new(),
            press: Press::default(),
            nav: Nav::None,
        }
    }

    fn fd(&self) -> RawFd {
        self.s.as_raw_fd()
    }

    pub(super) fn send(&self, f: &Frame) -> Result<(), String> {
        let mut out = Vec::new();
        f.encode(&mut out);
        os::send(&self.s, &out, &[]).map_err(|e| format!("writing: {e}"))
    }

    /// An answer about input (the pointer's shape, copied text, a link
    /// to open): a display end agreed on an older version sends no input
    /// and is sent none of these.
    pub(super) fn send_input(&self, f: &Frame) -> Result<(), String> {
        match self.version >= madcawl_wire::input::SINCE {
            true => self.send(f),
            false => Ok(()),
        }
    }

    /// Reads what came, answering every whole frame in it.
    fn read(&mut self) -> Result<(), String> {
        let mut chunk = [0u8; 4096];
        let n = os::recv(&self.s, &mut chunk, &mut self.fds).map_err(|e| format!("reading: {e}"))?;
        if n == 0 {
            return Err("the display end hung up".into());
        }
        if self.buf.len() + n > MAX_FRAME + 4 || self.fds.len() > MAX_BUFFERS {
            return Err("more than a frame's worth".into());
        }
        self.buf.extend_from_slice(&chunk[..n]);
        loop {
            let f = match Frame::decode(&self.buf) {
                Ok((f, used)) => {
                    self.buf.drain(..used);
                    f
                }
                Err(FrameError::Short) => return Ok(()),
                Err(e) => return Err(format!("a bad frame: {e:?}")),
            };
            self.frame(&f)?;
        }
    }

    fn frame(&mut self, f: &Frame) -> Result<(), String> {
        if self.version == 0 {
            return self.hello(f);
        }
        match f.kind {
            kind::SURFACE => self.surface(f),
            kind::RELEASED => self.released(display::released_seq(f).map_err(|e| e.to_string())?),
            kind::VISIBLE => {
                let shown = madcawl_wire::input::visible_of(f).map_err(|e| e.to_string())?;
                self.owed |= shown && self.hidden;
                self.hidden = !shown;
                Ok(())
            }
            kind::SCROLL | kind::POINTER | kind::KEY | kind::COPY | kind::PASTE => {
                self.input.push(f.clone());
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn hello(&mut self, f: &Frame) -> Result<(), String> {
        if f.kind != kind::HELLO {
            return Err(format!("kind {} before the hello", f.kind));
        }
        let theirs = Hello::from_frame(f).map_err(|e| e.to_string())?;
        let (answer, outcome) = Hello::answer(display::RANGE, &theirs);
        self.send(&answer.frame(kind::HELLO))?;
        match outcome {
            Outcome::Agreed(v) => {
                self.version = v;
                Ok(())
            }
            o => Err(format!("no version both speak: {o:?}")),
        }
    }

    /// Frees the buffer commit `seq` holds. A commit sent before the
    /// latest surface came holds nothing, and its release (the display
    /// end dropping the old buffer, or a commit crossing the new surface)
    /// is passed over; only a commit never sent breaks the protocol.
    fn released(&mut self, seq: u64) -> Result<(), String> {
        if let Some(slot) = self.held.iter_mut().find(|h| **h == Some(seq)) {
            *slot = None;
            return Ok(());
        }
        match seq <= self.seq {
            true => Ok(()),
            false => Err(format!("a release of commit {seq}, past the last sent, {}", self.seq)),
        }
    }

    /// Takes a new surface: its buffers mapped once their headers are
    /// found to be what the frame states. The old one goes, and nothing
    /// it held is waited on.
    fn surface(&mut self, f: &Frame) -> Result<(), String> {
        let fds = std::mem::take(&mut self.fds);
        let s = Surface::from_frame(f, fds.len()).map_err(|e| e.to_string())?;
        if let Some((old, _)) = &self.surface
            && s.epoch <= old.epoch
        {
            return Err(format!("surface epoch {} after {}", s.epoch, old.epoch));
        }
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

    /// Draws `page` into a free buffer and commits it, when a drawing is
    /// owed and a buffer is free.
    fn draw(&mut self, page: &mut Page) -> Result<(), String> {
        let Some((s, maps)) = &mut self.surface else { return Ok(()) };
        let Some(i) = (0..maps.len()).find(|&i| self.held[i].is_none()) else { return Ok(()) };
        if !self.owed || self.hidden {
            return Ok(());
        }
        let (b, epoch) = (s.buffers[i], s.epoch);
        let scale = s.scale as f32 / 100.0;
        page.fit((b.width as f32 / scale, b.height as f32 / scale));
        let m = &mut maps[i];
        let rows = b.stride as usize * b.height as usize;
        let data = &mut m.bytes_mut()[HEADER_LEN..HEADER_LEN + rows];
        data.fill(0);
        let mut canvas = Canvas { data, width: b.width as usize, height: b.height as usize, stride: b.stride as usize };
        let (doc_width, doc_height) = page.paint_viewport(scale, &mut canvas);
        let (scroll_x, scroll_y) = page.scrolled();
        self.seq += 1;
        m.set_generation(self.seq);
        self.held[i] = Some(self.seq);
        self.owed = false;
        let dirty = PxRect { x: 0, y: 0, w: b.width, h: b.height };
        self.send(&Commit { epoch, seq: self.seq, buffer: i as u32, dirty, doc_width, doc_height, scroll_x, scroll_y }.frame_for(self.version))
    }
}

impl Page {
    /// A viewport of `size` CSS px, when it is not that already.
    fn fit(&mut self, size: (f32, f32)) {
        if (self.width, self.height) != size {
            (self.width, self.height) = size;
            self.doc.resize(size);
        }
    }

    /// Lays out, paints and rasters the viewport where it is scrolled to
    /// into `canvas` at `scale`, as a screenshot of the viewport is drawn;
    /// the document's size, CSS px.
    pub(crate) fn paint_viewport(&mut self, scale: f32, canvas: &mut Canvas) -> (u32, u32) {
        let view = self.geometry().viewport;
        let bottom = self.geometry().bottom().max(self.height);
        let area = RectF { x: view.x, y: view.y, w: canvas.width as f32 / scale, h: canvas.height as f32 / scale };
        let mut layout = Layout::new(&self.doc.dom, &self.doc.styles, self.width, self.height);
        layout.fragments();
        let list = madcawl_paint::paint(&mut layout, &self.doc.dom, &self.doc.styles, Some(area));
        Raster { view: area, scale }.draw_into(&list, &mut layout.shaper().fonts, canvas);
        (self.width.ceil() as u32, bottom.ceil() as u32)
    }
}

impl Conn<'_> {
    pub fn with_display(mut self, d: Option<Channel>) -> Self {
        self.display = d;
        self
    }

    /// With a display channel, serves it until the host's channel `host`
    /// has something to read: `None`, for the caller to read it. A pane
    /// page never goes idle, so there is no time limit.
    pub(super) fn serve_display(&mut self, host: RawFd) -> Option<Got> {
        let Some(d) = &self.display else { return None };
        let mut d_fd = d.fd();
        let (mut fds, mut ready) = (Vec::with_capacity(3), Vec::with_capacity(3));
        loop {
            let nav = self.navigation_wake();
            if let Err(e) = self.draw_owed() {
                self.close_display(&e);
                return None;
            }
            // a request a question's wait read already is not seen on the socket
            if self.shared.link.as_ref().is_some_and(|l| l.has_request()) {
                return None;
            }
            fds.clear();
            fds.extend([host, d_fd]);
            fds.extend(nav.and_then(|(fd, _)| fd));
            if activation::readable_any(&fds, &mut ready, nav.and_then(|(_, wait)| wait)).is_err() {
                return Some(Got::Closed);
            }
            let (from_host, from_display) = (ready[0], ready[1]);
            if nav.is_some() && (ready.get(2) == Some(&true) || !from_host && !from_display) {
                self.navigation_step();
            }
            if from_display {
                let r = self.display.as_mut().map_or(Ok(()), Channel::read).and_then(|()| self.apply_input());
                if let Err(e) = r {
                    self.close_display(&e);
                    return None;
                }
            }
            if from_host {
                return None;
            }
            d_fd = self.display.as_ref()?.fd();
        }
    }

    fn draw_owed(&mut self) -> Result<(), String> {
        let (Some(d), Some(p)) = (self.display.as_mut(), self.pages.first_mut()) else { return Ok(()) };
        d.draw(p)
    }

    /// A request was answered that may have changed the page.
    pub(super) fn display_owed(&mut self) {
        if let Some(d) = &mut self.display {
            d.owed = true;
        }
    }

    fn close_display(&mut self, why: &str) {
        eprintln!("madcawl-shell: session {}: the display channel closed: {why}", self.id);
        self.display = None;
    }
}
