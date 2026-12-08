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
mod requester;
pub mod hpack;
mod io;
mod request;

pub use self::core::{CONN_WINDOW, Core, Cut, MAX_REPLIES, MAX_STREAMS, STREAM_WINDOW, code};

use crate::error::NetError;
use crate::sock::{Cancel, Wake};
use crate::stream::Stream;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Called, with no lock held, when a connection has no stream open any
/// more or its I/O thread ended.
pub type OnChange = Arc<dyn Fn() + Send + Sync>;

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
    on_change: Option<OnChange>,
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
    /// Requests waiting for a stream go on with an error that lets them
    /// go again elsewhere.
    pub fn close(&self) {
        let mut s = self.shared.lock();
        s.closing = true;
        s.notify();
        drop(s);
        self.shared.kick();
    }

    /// Has `f` called when the connection goes idle or ends.
    pub fn on_change(&self, f: OnChange) {
        self.shared.lock().on_change = Some(f);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod conn_tests;
