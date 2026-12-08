//! Keep-alive connections by origin. At most `per_origin` HTTP/1.1
//! connections to one origin are in use at a time, or one HTTP/2
//! connection; more requests wait their turn in arrival order, at most
//! `max_queued` of them per origin, for as long as their own deadline
//! allows. At most `max_total` connections are open in all and at most
//! `max_idle` of them idle, HTTP/1.1 and HTTP/2 alike; past either the
//! least recently used idle one closes, and with none idle a request
//! needing a new connection waits for one to close. An idle connection
//! older than `idle_timeout` is closed when next looked at. There is no
//! timer: expiry is checked when a request comes, a connection goes back
//! idle, or an HTTP/2 connection takes its last stream or ends.

mod route;
mod state;

pub use route::{Opening, Route};

use crate::error::NetError;
use crate::sock::{Cancel, Wake};
use crate::stream::Stream;
use state::State;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub tls: bool,
    pub host: String,
    pub port: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct PoolLimits {
    pub per_origin: usize,
    pub max_idle: usize,
    pub idle_timeout: Duration,
    /// requests waiting for a slot to one origin; one more is refused
    pub max_queued: usize,
    /// connections open at once, all origins and both protocols together
    pub max_total: usize,
}

impl Default for PoolLimits {
    fn default() -> Self {
        PoolLimits { per_origin: 6, max_idle: 32, idle_timeout: Duration::from_secs(60), max_queued: 256, max_total: 256 }
    }
}

struct Shared {
    limits: PoolLimits,
    state: Mutex<State>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// An HTTP/2 connection took its last stream or ended.
    fn h2_changed(&self) {
        let mut gone = Vec::new();
        let mut s = self.lock();
        s.sweep_h2(self.limits.idle_timeout);
        s.trim_idle(self.limits.max_idle, 0, &mut gone);
        s.wake_room();
        drop(s);
        drop(gone);
    }
}

impl Wake for Shared {
    // under the lock: a waiter checks its cancellation under it before
    // waiting, so this notification cannot fall between the two
    fn wake(&self) {
        let s = self.lock();
        for turn in s.queues.values().flatten().chain(&s.room) {
            turn.notify_one();
        }
        for o in s.opening.values() {
            o.cv.notify_all();
        }
    }
}

pub struct Pool {
    shared: Arc<Shared>,
}

/// A claim on one of an origin's connection slots, given back on drop.
pub struct Slot<'a> {
    pool: &'a Pool,
    key: Key,
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let mut s = self.pool.lock();
        if let Some(n) = s.active.get_mut(&self.key) {
            *n -= 1;
            if *n == 0 {
                s.active.remove(&self.key);
            }
            s.active_count -= 1;
        }
        s.wake_front(&self.key);
        s.wake_room();
    }
}

impl Slot<'_> {
    pub fn key(&self) -> &Key {
        &self.key
    }
}

/// What `checkout` gave.
pub enum Checkout<'a> {
    /// a slot, with the most recently idled live connection to the origin
    /// if there was one and the caller had none
    Slot(Slot<'a>, Option<Stream>),
    /// the origin got an HTTP/2 connection meanwhile: route again
    H2,
}

impl Drop for Pool {
    fn drop(&mut self) {
        for (_, c) in self.lock().h2.drain() {
            c.close();
        }
    }
}

impl Pool {
    pub fn new(limits: PoolLimits) -> Self {
        Pool { shared: Arc::new(Shared { limits, state: Mutex::new(State::default()) }) }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.shared.lock()
    }

    fn limits(&self) -> &PoolLimits {
        &self.shared.limits
    }

    fn woken<'c>(&self, cancel: Option<&'c Cancel>) -> Option<crate::sock::Waking<'c>> {
        let shared: Weak<dyn Wake> = Arc::downgrade(&self.shared) as Weak<Shared>;
        cancel.map(|c| c.wake_on_cancel(shared))
    }

    /// Idle HTTP/1.1 connections.
    pub fn idle_count(&self) -> usize {
        self.lock().idle_count
    }

    /// Requests waiting for a slot, all origins together.
    pub fn waiting(&self) -> usize {
        self.lock().queues.values().map(VecDeque::len).sum()
    }

    /// HTTP/2 connections currently held, all origins together.
    pub fn h2_count(&self) -> usize {
        self.lock().h2.len()
    }

    /// Connections open or being opened, all origins together.
    pub fn total(&self) -> usize {
        self.lock().total()
    }

    /// Takes a slot for `key`, after every request that came before it for
    /// the same origin. With `with_stream` the caller brings the new
    /// connection it will use; otherwise it gets the most recently idled
    /// live connection to the origin, if any, and a slot is given only
    /// when there is such a connection or room for a new one. The wait
    /// ends only with a slot, the origin's HTTP/2 connection (unless
    /// `with_stream`), the deadline or `cancel`.
    pub fn checkout(
        &self,
        key: &Key,
        deadline: Instant,
        cancel: Option<&Cancel>,
        with_stream: bool,
    ) -> Result<Checkout<'_>, NetError> {
        let _woken = self.woken(cancel);
        let mut gone = Vec::new();
        let mut s = self.lock();
        let queued = s.queues.get(key).map_or(0, VecDeque::len);
        if queued >= self.limits().max_queued {
            let (host, port) = (&key.host, key.port);
            return Err(NetError::Refused(format!("{queued} requests already wait for a connection to {host}:{port}")));
        }
        let turn = Arc::new(Condvar::new());
        s.queues.entry(key.clone()).or_default().push_back(turn.clone());
        let got = loop {
            if cancel.is_some_and(Cancel::is_cancelled) {
                break Err(NetError::Cancelled);
            }
            if !with_stream && s.h2_usable(key) {
                break Ok(false);
            }
            let front = s.queues.get(key).and_then(VecDeque::front).is_some_and(|f| Arc::ptr_eq(f, &turn));
            let slot = front && s.has_room(key, self.limits().per_origin);
            if slot && (with_stream || s.idle.contains_key(key) || s.make_room(self.limits().max_total, &mut gone)) {
                break Ok(true);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break Err(NetError::Deadline);
            }
            if slot && !s.room.iter().any(|t| Arc::ptr_eq(t, &turn)) {
                s.room.push(turn.clone());
            }
            s = turn.wait_timeout(s, left).unwrap().0;
        };
        s.room.retain(|t| !Arc::ptr_eq(t, &turn));
        s.leave(key, &turn);
        if !got? {
            return Ok(Checkout::H2);
        }
        *s.active.entry(key.clone()).or_default() += 1;
        s.active_count += 1;
        let slot = Slot { pool: self, key: key.clone() };
        let (mut found, mut taken) = (None, 0);
        if let Some(list) = s.idle.get_mut(key).filter(|_| !with_stream) {
            while let Some((stream, since)) = list.pop() {
                taken += 1;
                if since.elapsed() < self.limits().idle_timeout && !stream.is_stale() {
                    found = Some(stream);
                    break;
                }
                gone.push(stream);
            }
            if list.is_empty() {
                s.idle.remove(key);
            }
        }
        s.idle_count -= taken;
        drop(s);
        drop(gone);
        Ok(Checkout::Slot(slot, found))
    }

    /// Puts a connection that finished an exchange cleanly back as idle.
    pub fn checkin(&self, slot: Slot<'_>, stream: Stream) {
        let mut gone = Vec::new();
        let mut s = self.lock();
        let timeout = self.limits().idle_timeout;
        s.sweep_h2(timeout);
        for list in s.idle.values_mut() {
            let (keep, old): (Vec<_>, Vec<_>) = list.drain(..).partition(|(_, t)| t.elapsed() < timeout);
            *list = keep;
            gone.extend(old.into_iter().map(|(st, _)| st));
        }
        s.idle_count -= gone.len();
        s.idle.retain(|_, l| !l.is_empty());
        if self.limits().max_idle > 0 {
            s.trim_idle(self.limits().max_idle, 1, &mut gone);
            s.idle.entry(slot.key.clone()).or_default().push((stream, Instant::now()));
            s.idle_count += 1;
        } else {
            gone.push(stream);
        }
        drop(s);
        drop(gone);
        drop(slot);
    }
}

#[cfg(test)]
mod tests;
