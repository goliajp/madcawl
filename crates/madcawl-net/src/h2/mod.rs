//! HTTP/2 to an origin that chose it by ALPN: one connection carries
//! every request to the origin at once, each on its own stream.
//!
//! The connection's socket belongs to one thread (`io.rs`) that sleeps in
//! kqueue until the socket or a request has something for it; there is no
//! timer. Requests run on their own threads as HTTP/1.1 ones do: each
//! opens a stream, then waits on its own condition variable for its
//! head and body, within the per-read timeout and the request's deadline.
//! A request beyond the server's concurrent stream limit waits for one to
//! close, in arrival order.

mod control;
mod core;
mod frames;
pub mod hpack;
mod io;

pub use self::core::{CONN_WINDOW, Core, Cut, MAX_STREAMS, STREAM_WINDOW, code};

use crate::error::NetError;
use crate::http1::{BodySink, RawResponse};
use crate::sock::{Cancel, Wake};
use crate::stream::Stream;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

/// Requests waiting for a stream on one connection; one more is refused.
const MAX_QUEUED: usize = 256;

pub(crate) struct State {
    pub core: Core,
    /// each open stream's requester
    turns: HashMap<u32, Arc<Condvar>>,
    /// requests waiting for a stream, front first
    queue: VecDeque<Arc<Condvar>>,
    /// no new streams; the connection ends once the last one closes
    pub closing: bool,
    /// the I/O thread ended; nothing more comes
    pub gone: bool,
    /// since when no stream is open
    idle_since: Option<Instant>,
    /// when the server last sent anything
    last_heard: Instant,
}

impl State {
    /// Wakes the requesters of the streams that have news, and the front
    /// of the queue when a stream may open or never will.
    pub(crate) fn notify(&mut self) {
        let touched = std::mem::take(&mut self.core.touched);
        let all = self.gone || self.core.error.is_some();
        if all {
            self.turns.values().for_each(|t| t.notify_one());
        } else {
            touched.iter().filter_map(|s| self.turns.get(s)).for_each(|t| t.notify_one());
        }
        if !self.core.accepts() || self.gone || self.closing {
            self.queue.iter().for_each(|t| t.notify_one());
        } else if self.core.can_open()
            && let Some(front) = self.queue.front()
        {
            front.notify_one();
        }
    }
}

pub(crate) struct Shared {
    state: Mutex<State>,
    waker: grpcx_io::Waker,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Has the I/O thread look at the connection's state again.
    fn kick(&self) {
        let _ = self.waker.wake();
    }
}

impl Wake for Shared {
    fn wake(&self) {
        let s = self.lock();
        s.turns.values().chain(s.queue.iter()).for_each(|t| t.notify_one());
    }
}

/// One HTTP/2 connection, shared by the requests to its origin.
pub struct Conn {
    shared: Arc<Shared>,
}

/// Why a request failed, and whether it may go again on another
/// connection: the server never saw it, or it is idempotent and nothing
/// of the response came before the connection was lost.
#[derive(Debug)]
pub struct Failure {
    pub error: NetError,
    pub retry: bool,
}

fn fatal(error: NetError) -> Failure {
    Failure { error, retry: false }
}

/// What one request on a connection is.
pub struct Exchange<'a> {
    pub method: &'a str,
    /// pseudo-headers first, names in lower case
    pub fields: Vec<(String, Vec<u8>)>,
    pub body: Option<&'a [u8]>,
    /// how long the response may go without progress
    pub io: Duration,
    pub deadline: Instant,
    pub cancel: Option<&'a Arc<Cancel>>,
    /// the body as sent
    pub max_body: usize,
}

fn idempotent(method: &str) -> bool {
    matches!(method, "GET" | "HEAD" | "OPTIONS" | "PUT" | "DELETE" | "TRACE")
}

impl Conn {
    /// Takes over `stream`, on which ALPN chose h2, and starts its I/O
    /// thread.
    pub fn start(stream: Stream) -> Result<Conn, NetError> {
        io::start(stream)
    }

    /// Whether a new request may use it.
    pub fn usable(&self) -> bool {
        let s = self.shared.lock();
        !s.closing && !s.gone && s.core.accepts()
    }

    /// How long no stream has been open, if none is.
    pub fn idle_for(&self) -> Option<Duration> {
        self.shared.lock().idle_since.map(|t| t.elapsed())
    }

    /// No new streams; the connection closes once the open ones are done.
    pub fn close(&self) {
        self.shared.lock().closing = true;
        self.shared.kick();
    }

    /// Waits for a stream, in arrival order; the guard it returns closes
    /// the stream when dropped.
    fn open(&self, x: &Exchange<'_>) -> Result<StreamGuard<'_>, Failure> {
        let mut s = self.shared.lock();
        if s.queue.len() >= MAX_QUEUED {
            return Err(fatal(NetError::Refused(format!("{} requests already wait for an HTTP/2 stream", s.queue.len()))));
        }
        let turn = Arc::new(Condvar::new());
        s.queue.push_back(turn.clone());
        let leave = |s: &mut State| {
            s.queue.retain(|t| !Arc::ptr_eq(t, &turn));
            s.notify();
        };
        loop {
            if x.cancel.is_some_and(|c| c.is_cancelled()) {
                leave(&mut s);
                return Err(fatal(NetError::Cancelled));
            }
            if s.closing || s.gone || !s.core.accepts() {
                leave(&mut s);
                let error = s.core.error.clone().unwrap_or_else(|| NetError::Http("http/2: connection closing".into()));
                return Err(Failure { error, retry: true });
            }
            let front = s.queue.front().is_some_and(|f| Arc::ptr_eq(f, &turn));
            if front && s.core.can_open() {
                s.queue.pop_front();
                break;
            }
            let left = x.deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                leave(&mut s);
                return Err(fatal(NetError::Deadline));
            }
            s = turn.wait_timeout(s, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        let sid = s.core.open(&x.fields, x.body, x.method == "HEAD");
        s.turns.insert(sid, turn.clone());
        s.idle_since = None;
        s.notify();
        drop(s);
        self.shared.kick();
        Ok(StreamGuard { shared: &self.shared, sid, turn, opened: Instant::now() })
    }

    /// One request and its response, the head and body handed to `sink`
    /// as they come.
    pub fn exchange(&self, x: &Exchange<'_>, sink: &mut dyn BodySink) -> Result<RawResponse, Failure> {
        let weak: Weak<dyn Wake> = Arc::downgrade(&self.shared) as Weak<Shared>;
        let _woken = x.cancel.map(|c| c.wake_on_cancel(weak));
        let g = self.open(x)?;
        let mut head = None;
        let mut wanted = false;
        let mut total = 0usize;
        let mut chunk = Vec::new();
        let mut s = g.shared.lock();
        let mut last = Instant::now();
        loop {
            if x.cancel.is_some_and(|c| c.is_cancelled()) {
                return Err(fatal(NetError::Cancelled));
            }
            if head.is_none()
                && let Some(h) = s.core.take_head(g.sid)
            {
                drop(s);
                wanted = sink.head(&h).map_err(fatal)?;
                head = Some(h);
                if !wanted {
                    return Ok(RawResponse { head: head.expect("just set"), reusable: true });
                }
                s = g.shared.lock();
                last = Instant::now();
                continue;
            }
            if head.is_some() && s.core.stream(g.sid).is_some_and(|st| !st.body.is_empty()) {
                s.core.take_body(g.sid, &mut chunk);
                let credit = !s.core.out.is_empty();
                drop(s);
                if credit {
                    g.shared.kick();
                }
                total += chunk.len();
                if total > x.max_body {
                    return Err(fatal(NetError::TooLarge("response body")));
                }
                if wanted {
                    sink.body(&chunk).map_err(fatal)?;
                }
                chunk.clear();
                s = g.shared.lock();
                last = Instant::now();
                continue;
            }
            if let Some(st) = s.core.stream(g.sid) {
                match &st.cut {
                    Some(Cut::Unprocessed) => {
                        let error = NetError::Http("http/2: the server did not process the request".into());
                        return Err(Failure { error, retry: true });
                    }
                    Some(Cut::Reset(c)) => return Err(fatal(NetError::Http(format!("http/2: the server reset the stream ({c:#x})")))),
                    Some(Cut::Failed(e)) => return Err(fatal(e.clone())),
                    None if st.end => {
                        let head = head.ok_or_else(|| fatal(NetError::Http("http/2: stream ended without a response".into())))?;
                        return Ok(RawResponse { head, reusable: true });
                    }
                    None => {}
                }
            }
            if s.gone || s.core.error.is_some() {
                let error = s.core.error.clone().unwrap_or_else(|| NetError::Http("http/2: connection lost".into()));
                return Err(Failure { error, retry: head.is_none() && idempotent(x.method) });
            }
            let now = Instant::now();
            let quiet = last + x.io;
            let until = quiet.min(x.deadline);
            if now >= until {
                if s.last_heard < g.opened {
                    // nothing at all from the server since the stream
                    // opened: no more streams for this connection
                    s.closing = true;
                    s.notify();
                }
                return Err(fatal(if now >= x.deadline { NetError::Deadline } else { NetError::ReadTimeout }));
            }
            s = g.turn.wait_timeout(s, until - now).unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

/// An open stream; dropping it closes the stream (reset if the response
/// is not all in) and lets the next waiting request have it.
struct StreamGuard<'a> {
    shared: &'a Arc<Shared>,
    sid: u32,
    turn: Arc<Condvar>,
    opened: Instant,
}

impl Drop for StreamGuard<'_> {
    fn drop(&mut self) {
        let mut s = self.shared.lock();
        s.core.close(self.sid);
        s.turns.remove(&self.sid);
        if s.core.is_idle() {
            s.idle_since = Some(Instant::now());
        }
        s.notify();
        drop(s);
        self.shared.kick();
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod conn_tests {
    use super::idempotent;

    #[test]
    fn only_idempotent_methods_go_again_after_a_loss() {
        assert!(idempotent("GET") && idempotent("PUT") && !idempotent("POST") && !idempotent("PATCH"));
    }
}
