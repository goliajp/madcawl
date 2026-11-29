//! One page's connection to the network service. The service runs at
//! most `ServerLimits::in_flight` fetches of a connection at a time and
//! refuses the rest, so the connection sends no more than that: a fetch
//! past it waits in one queue with every other kind of request of the
//! page, in the order they were asked for, and goes out when one in
//! flight ends. Only past `MAX_WAITING` requests, or `MAX_WAITING_BYTES`
//! of their bodies, does a request fail at once, with an ERROR frame read
//! ahead of the connection.
//!
//! Past its reserve (`ServerLimits::reserve`, at least one) a fetch also
//! needs a place in a pool all connections share. One the service had no
//! place for goes back to the head of the queue and is sent again when
//! one of this connection's own fetches ends, the service having given
//! that one's place back before its last frame; with none of its own in
//! flight it is sent again at once, within the reserve. So a connection
//! whose share of the pool other connections took goes on at its
//! reserve's pace and is not told when the pool frees up: nothing polls
//! the service and no timer runs for it.
//!
//! A navigation never waits behind the document it leaves: a connection
//! with fetches in flight is replaced (`Net::navigate`), and the service
//! cancels a connection's fetches when it is dropped, there being no
//! frame to cancel one. A connection that replaces another goes on with
//! its request ids, and every request the old one had in flight or
//! waiting ends with an ERROR read first, so none is lost unanswered.

use std::collections::VecDeque;
use std::io;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use madcawl_net::wire::{Frame, kind, tag};
use madcawl_netd::ServerLimits;

use super::net::Net;
use super::netctl::{read_frame, write_with_id};

/// The most requests of one connection waiting for a place.
pub const MAX_WAITING: usize = 1024;
/// The most bytes of request bodies waiting for a place.
pub const MAX_WAITING_BYTES: usize = 64 << 20;
const TOO_MANY: &str = "more requests are waiting for the network service than a page may queue";
const ABORTED: &str = "aborted by its script before it was sent";
const LOST: &str = "the connection to the network service it was sent on was replaced";

pub struct NetConn {
    pub(super) s: UnixStream,
    pub(super) buf: Vec<u8>,
    pub(super) token: Vec<u8>,
    next_id: u64,
    limit: usize,
    /// Fetches sent and not ended, each with its frame until the service
    /// answers anything but a refusal for want of room
    running: Vec<(u64, Option<Frame>)>,
    waiting: VecDeque<(u64, Frame)>,
    waiting_bytes: usize,
    /// `MAX_WAITING` and `MAX_WAITING_BYTES`
    caps: (usize, usize),
    /// Frames made here, read ahead of the connection's
    ready: VecDeque<Frame>,
}

fn body_len(f: &Frame) -> usize {
    f.field(tag::BODY).map_or(0, <[u8]>::len)
}

impl NetConn {
    /// Connects to the service at `socket` and opens the connection with
    /// HELLO and the registration `token`, waiting until `by` for the
    /// service to take it.
    pub(super) fn open(socket: &Path, token: Vec<u8>, write_wait: Duration, by: Instant) -> io::Result<NetConn> {
        debug_assert!(ServerLimits::default().reserve() >= 1, "a connection with none of its own in flight is let send one");
        let mut s = UnixStream::connect(socket)?;
        s.set_write_timeout(Some(write_wait))?;
        let mut conn = NetConn::over(s.try_clone()?, token, ServerLimits::default().in_flight);
        Frame::new(kind::HELLO).num(tag::ID, 0).bytes(tag::TOKEN, &conn.token).write_to(&mut s)?;
        match conn.next(by)? {
            Some(f) if f.kind == kind::HELLO && f.get_num(tag::OK) == Some(1) => Ok(conn),
            Some(_) => Err(io::Error::other("the network service refused the host's connection")),
            None => Err(io::Error::new(io::ErrorKind::TimedOut, "the network service did not take the connection in time")),
        }
    }

    /// A connection on `s`, at most `limit` fetches in flight.
    pub(super) fn over(s: UnixStream, token: Vec<u8>, limit: usize) -> NetConn {
        let (running, waiting, ready) = (Vec::with_capacity(limit), VecDeque::new(), VecDeque::new());
        let caps = (MAX_WAITING, MAX_WAITING_BYTES);
        NetConn { s, buf: Vec::new(), token, next_id: 1, limit, running, waiting, waiting_bytes: 0, caps, ready }
    }

    /// Sends a request, or queues a FETCH while `limit` are in flight;
    /// its id.
    pub fn fetch(&mut self, mut f: Frame) -> io::Result<u64> {
        let id = self.next_id;
        self.next_id += 1;
        if f.kind != kind::FETCH {
            write_with_id(&mut self.s, &mut f, id)?;
        } else if self.running.len() < self.limit && self.waiting.is_empty() {
            self.send(id, f)?;
        } else if self.waiting.len() == self.caps.0 || self.waiting_bytes + body_len(&f) > self.caps.1 {
            self.ready.push_back(Frame::new(kind::ERROR).num(tag::ID, id).str(tag::MESSAGE, TOO_MANY));
        } else {
            self.waiting_bytes += body_len(&f);
            self.waiting.push_back((id, f));
        }
        Ok(id)
    }

    fn send(&mut self, id: u64, mut f: Frame) -> io::Result<()> {
        write_with_id(&mut self.s, &mut f, id)?;
        self.running.push((id, Some(f)));
        Ok(())
    }

    /// Sends what waits while there is room.
    fn send_waiting(&mut self) -> io::Result<()> {
        while self.running.len() < self.limit
            && let Some((id, f)) = self.waiting.pop_front()
        {
            self.waiting_bytes -= body_len(&f);
            self.send(id, f)?;
        }
        Ok(())
    }

    /// Lets go of the waiting requests `which` picks: those of a document
    /// that is gone.
    pub fn drop_waiting(&mut self, which: impl Fn(u64) -> bool) {
        self.waiting.retain(|(id, _)| !which(*id));
        self.waiting_bytes = self.waiting.iter().map(|(_, f)| body_len(f)).sum();
    }

    /// Request `id`'s script aborted it: one still waiting is not sent
    /// and ends with an ERROR read first; one sent runs to its end.
    pub fn abort_waiting(&mut self, id: u64) {
        let Some(i) = self.waiting.iter().position(|(w, _)| *w == id) else { return };
        let (_, f) = self.waiting.remove(i).expect("found just now");
        self.waiting_bytes -= body_len(&f);
        self.ready.push_back(Frame::new(kind::ERROR).num(tag::ID, id).str(tag::MESSAGE, ABORTED));
    }

    /// Whether a fetch sent on the connection has not ended.
    pub fn has_running(&self) -> bool {
        !self.running.is_empty()
    }

    /// Takes the place of `old`: ids go on from its, its frames not read
    /// yet are read first, and each request it had in flight or waiting
    /// ends with an ERROR.
    fn succeed(&mut self, mut old: NetConn) {
        self.next_id = self.next_id.max(old.next_id);
        let lost = old.running.iter().map(|(id, _)| *id).chain(old.waiting.iter().map(|(id, _)| *id));
        let lost: Vec<Frame> = lost.map(|id| Frame::new(kind::ERROR).num(tag::ID, id).str(tag::MESSAGE, LOST)).collect();
        old.ready.extend(lost);
        old.ready.append(&mut self.ready);
        self.ready = std::mem::take(&mut old.ready);
    }

    /// The next frame, or `None` once `deadline` passes with no whole
    /// frame in.
    pub fn next(&mut self, deadline: Instant) -> io::Result<Option<Frame>> {
        loop {
            if let Some(f) = self.ready.pop_front() {
                return Ok(Some(f));
            }
            let Some(f) = read_frame(&mut self.s, &mut self.buf, deadline)? else { return Ok(None) };
            if self.took(&f)? {
                return Ok(Some(f));
            }
        }
    }

    /// Notes what `f` says of a fetch in flight; whether it goes on to
    /// the reader, which a refusal for want of room does not: its fetch
    /// waits again, first in line.
    fn took(&mut self, f: &Frame) -> io::Result<bool> {
        let id = f.get_num(tag::ID);
        let Some(i) = self.running.iter().position(|(r, _)| Some(*r) == id) else { return Ok(true) };
        let busy = f.kind == kind::ERROR && f.get_num(tag::BUSY) == Some(1);
        match (busy, f.kind) {
            (true, _) => {
                let (id, sent) = self.running.swap_remove(i);
                let Some(sent) = sent else {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "the network service refused a fetch it had begun to answer"));
                };
                // with none of its own left to end, room is the service's to make at once
                match self.running.is_empty() {
                    true => self.send(id, sent)?,
                    false => {
                        self.waiting_bytes += body_len(&sent);
                        self.waiting.push_front((id, sent));
                    }
                }
                return Ok(false);
            }
            (false, kind::END | kind::ERROR) => {
                self.running.swap_remove(i);
                self.send_waiting()?;
            }
            (false, _) => self.running[i].1 = None,
        }
        Ok(true)
    }

    /// A frame is ready to take without reading the connection: a wait
    /// on the descriptor would not see it.
    pub fn has_frame(&self) -> bool {
        !self.ready.is_empty() || !self.buf.is_empty() && Frame::decode(&self.buf).is_ok()
    }

    /// The connection's descriptor, for waiting on it with others.
    pub fn fd(&self) -> std::os::fd::RawFd {
        std::os::fd::AsRawFd::as_raw_fd(&self.s)
    }
}

impl Net {
    /// Sends a FETCH for a page of session `session` on `conn`, connected
    /// first when it is not; its id. A connection to a network process
    /// that has since been replaced gets one more try on a new one, which
    /// takes the old one's place.
    pub fn fetch(&self, conn: &mut Option<NetConn>, session: u32, f: Frame) -> io::Result<u64> {
        if let Some(c) = conn.as_mut()
            && let Ok(id) = c.fetch(f.clone())
        {
            return Ok(id);
        }
        let mut fresh = self.connect(session)?;
        if let Some(old) = conn.take() {
            fresh.succeed(old);
        }
        conn.insert(fresh).fetch(f)
    }

    /// Sends a navigation's FETCH as `fetch` does, on a new connection
    /// when `conn` has fetches in flight: the old one, dropped, has the
    /// service cancel the leaving document's requests, and its
    /// registration is released.
    pub fn navigate(&self, conn: &mut Option<NetConn>, session: u32, f: Frame) -> io::Result<u64> {
        if conn.as_ref().is_some_and(NetConn::has_running) {
            let mut fresh = self.connect(session)?;
            let old = conn.take().expect("checked just now");
            self.release(&old);
            fresh.succeed(old);
            *conn = Some(fresh);
        }
        self.fetch(conn, session, f)
    }
}

#[cfg(test)]
#[path = "netconn_tests.rs"]
mod tests;
