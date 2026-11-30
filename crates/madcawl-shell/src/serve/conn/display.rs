//! A content process's end of a display channel. The display end sends
//! `SURFACE` with its shared-memory buffers; this side checks each
//! buffer's header against the frame, draws the pane page's viewport
//! into a buffer the display end is not reading, sets the buffer's
//! generation and sends `COMMIT`. It draws when a surface comes, after
//! a request or the person's input that may have changed the page, and
//! when a buffer comes back while a drawing is owed; nothing else wakes
//! it, so an idle pane costs nothing. A hidden pane is not drawn, and
//! its document's animation frames stop, until it is shown again. The
//! viewport is the surface's size over its scale, so a pane made larger
//! or smaller sends a new surface and nothing else.
//!
//! From version 4 the display end may give list buffers and an atlas
//! instead (`display_lists.rs`); a later surface of either kind replaces
//! the one before.
//!
//! The display end is checked as any peer is: a frame that breaks the
//! protocol closes the channel, and the page goes on without it.

use std::os::fd::{AsRawFd as _, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::time::Instant;

use madcawl_paint::Canvas;
use madcawl_wire::display::{self, Commit, MAX_BUFFERS, PxRect, Surface, kind};
use madcawl_wire::os::{self, Mapping};
use madcawl_wire::shm::HEADER_LEN;
use madcawl_wire::{Frame, FrameError, Hello, MAX_FRAME, Outcome};

use super::Conn;
use super::display_input::{Nav, Press};
use super::scripts::sooner;
use crate::serve::activation;
use crate::serve::link::Link;
use crate::serve::page::Page;
use crate::serve::wire::Got;

#[path = "display_lists.rs"]
mod lists;

pub(crate) struct Channel {
    s: UnixStream,
    /// The host, told once the display end is first heard from
    host: Option<Arc<Link>>,
    buf: Vec<u8>,
    fds: Vec<OwnedFd>,
    /// The version agreed in the hello, 0 before it
    version: u32,
    surface: Option<(Surface, Vec<Mapping>)>,
    lists: Option<lists::Lists>,
    /// The commit each buffer holds until the display end releases it
    held: [Option<u64>; MAX_BUFFERS],
    seq: u64,
    pub(super) owed: bool,
    pub(super) hidden: bool,
    /// The input frames of the last read, for the page: at most what one
    /// read's chunk holds
    pub(super) input: Vec<Frame>,
    pub(super) press: Press,
    pub(super) nav: Nav,
    /// The page's address as the last commit that carried one said
    sent_url: String,
}

impl Channel {
    pub fn new(fd: OwnedFd, host: Arc<Link>) -> Channel {
        let s = UnixStream::from(fd);
        Channel {
            s,
            host: Some(host),
            buf: Vec::new(),
            fds: Vec::new(),
            version: 0,
            surface: None,
            lists: None,
            held: [None; MAX_BUFFERS],
            seq: 0,
            owed: false,
            hidden: false,
            input: Vec::new(),
            press: Press::default(),
            nav: Nav::None,
            sent_url: String::new(),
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
        if let Some(host) = self.host.take()
            && let Err(e) = host.display_heard()
        {
            eprintln!("madcawl-shell: telling the host the display end spoke: {e}");
        }
        // a list surface brings its atlases besides its buffers
        if self.buf.len() + n > MAX_FRAME + 4 || self.fds.len() > MAX_BUFFERS + madcawl_wire::atlas::PER_PANE as usize {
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

    /// Draws `page` into a free buffer and commits it, when a drawing is
    /// owed and a buffer is free.
    pub(super) fn draw(&mut self, page: &mut Page) -> Result<(), String> {
        if self.lists.is_some() {
            return self.draw_list(page);
        }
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

impl Conn<'_> {
    pub fn with_display(mut self, d: Option<Channel>) -> Self {
        self.display = d;
        self
    }

    /// The host's `ATTACH`: the descriptor it came with is the pane's
    /// display channel from now on. The page is as it was; the new
    /// display end says hello and sends a surface, and is drawn for.
    pub(super) fn attach_display(&mut self) -> Frame {
        let Some(link) = self.shared.link.clone() else { return crate::serve::error_frame(crate::serve::code::UNKNOWN, "no host") };
        let Some(fd) = link.take_fd() else {
            return crate::serve::error_frame(crate::serve::code::BAD_REQUEST, "an attach without a display channel");
        };
        self.display = Some(Channel::new(fd, link));
        Frame::new(madcawl_agent::kind::RESULT)
    }

    /// With a display channel, serves it until the host's channel `host`
    /// has something to read: `None`, for the caller to read it. The
    /// pages' scripts get their turns meanwhile. A pane page never goes
    /// idle, so there is no time limit.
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
            let first_script = fds.len();
            let script_due = self.script_waits(&mut fds);
            let scripts_at = script_due.map(|d| Instant::now() + d);
            if activation::readable_any(&fds, &mut ready, sooner(nav.and_then(|(_, wait)| wait), script_due)).is_err() {
                return Some(Got::Closed);
            }
            let (from_host, from_display) = (ready[0], ready[1]);
            if nav.is_some() && (first_script == 3 && ready[2] || !from_host && !from_display) {
                self.navigation_step();
            }
            if ready[first_script..].contains(&true) || scripts_at.is_some_and(|t| Instant::now() >= t) {
                self.run_scripts_shown();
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

    /// A request was answered that may have changed the page.
    pub(super) fn display_owed(&mut self) {
        if let Some(d) = &mut self.display {
            d.owed = true;
        }
    }
}
