//! Keep-alive connections by origin. At most `per_origin` connections to
//! one origin are in use at a time; more requests wait their turn in
//! arrival order, at most `max_queued` of them per origin, for as long as
//! their own deadline allows. At most `max_idle` connections sit idle in
//! all (the longest idle goes first), and an idle connection older than
//! `idle_timeout` is closed when next looked at. There is no timer:
//! expiry is checked on checkout and checkin.

use crate::error::NetError;
use crate::h2;
use crate::sock::{Cancel, Wake};
use crate::stream::Stream;
use std::collections::{HashMap, HashSet, VecDeque};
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
}

impl Default for PoolLimits {
    fn default() -> Self {
        PoolLimits { per_origin: 6, max_idle: 32, idle_timeout: Duration::from_secs(60), max_queued: 256 }
    }
}

#[derive(Default)]
struct State {
    idle: HashMap<Key, Vec<(Stream, Instant)>>,
    idle_count: usize,
    active: HashMap<Key, usize>,
    /// each waiter's own condvar, front first: only the front may take a
    /// slot, so only it is woken when one frees
    queues: HashMap<Key, VecDeque<Arc<Condvar>>>,
    h2: HashMap<Key, Arc<h2::Conn>>,
    /// origins whose server chose HTTP/2 the last time
    known_h2: HashSet<Key>,
    /// origins whose HTTP/2 connection one request is opening, with
    /// what the others to it wait on
    opening: HashMap<Key, Arc<Condvar>>,
}

/// Origins remembered as speaking HTTP/2; past it the memory starts over.
const MAX_KNOWN_H2: usize = 256;

impl State {
    fn has_room(&self, key: &Key, per_origin: usize) -> bool {
        self.active.get(key).copied().unwrap_or(0) < per_origin
    }

    fn wake_front(&self, key: &Key) {
        if let Some(front) = self.queues.get(key).and_then(VecDeque::front) {
            front.notify_one();
        }
    }

    fn leave(&mut self, key: &Key, turn: &Arc<Condvar>) {
        let Some(q) = self.queues.get_mut(key) else { return };
        q.retain(|t| !Arc::ptr_eq(t, turn));
        if q.is_empty() {
            self.queues.remove(key);
        }
        self.wake_front(key);
    }
}

struct Shared {
    state: Mutex<State>,
}

impl Wake for Shared {
    // under the lock: a waiter checks its cancellation under it before
    // waiting, so this notification cannot fall between the two
    fn wake(&self) {
        let s = self.state.lock().unwrap();
        for turn in s.queues.values().flatten() {
            turn.notify_one();
        }
        for turn in s.opening.values() {
            turn.notify_all();
        }
    }
}

pub struct Pool {
    limits: PoolLimits,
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
        }
        s.wake_front(&self.key);
    }
}

impl Slot<'_> {
    pub fn key(&self) -> &Key {
        &self.key
    }
}

/// How a request reaches its origin.
pub enum Route<'a> {
    /// over this HTTP/2 connection
    H2(Arc<h2::Conn>),
    /// the origin spoke HTTP/2 before: this request opens its connection
    /// while the others wait (see `adopt` and `forget`)
    Open(Opening<'a>),
    /// HTTP/1.1, through `checkout`
    H1,
}

/// The claim of the request opening an origin's HTTP/2 connection; the
/// requests waiting for it go on when it drops.
pub struct Opening<'a> {
    pool: &'a Pool,
    key: Key,
}

impl Drop for Opening<'_> {
    fn drop(&mut self) {
        if let Some(turn) = self.pool.lock().opening.remove(&self.key) {
            turn.notify_all();
        }
    }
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
        Pool { limits, shared: Arc::new(Shared { state: Mutex::new(State::default()) }) }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.shared.state.lock().unwrap()
    }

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

    /// Drops the HTTP/2 connections that took their last stream or
    /// failed, and closes the ones idle for `idle_timeout`.
    fn sweep_h2(&self, s: &mut State) {
        let timeout = self.limits.idle_timeout;
        s.h2.retain(|_, c| {
            if c.idle_for().is_some_and(|d| d >= timeout) {
                c.close();
                return false;
            }
            c.usable()
        });
    }

    /// Where a request to `key` goes; waits only while another request
    /// opens the origin's HTTP/2 connection.
    pub fn route(&self, key: &Key, deadline: Instant, cancel: Option<&Cancel>) -> Result<Route<'_>, NetError> {
        let shared: Weak<dyn Wake> = Arc::downgrade(&self.shared) as Weak<Shared>;
        let _woken = cancel.map(|c| c.wake_on_cancel(shared));
        let mut s = self.lock();
        loop {
            self.sweep_h2(&mut s);
            if let Some(c) = s.h2.get(key) {
                return Ok(Route::H2(c.clone()));
            }
            if !s.known_h2.contains(key) {
                return Ok(Route::H1);
            }
            let Some(turn) = s.opening.get(key).cloned() else {
                s.opening.insert(key.clone(), Arc::new(Condvar::new()));
                return Ok(Route::Open(Opening { pool: self, key: key.clone() }));
            };
            if cancel.is_some_and(Cancel::is_cancelled) {
                return Err(NetError::Cancelled);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(NetError::Deadline);
            }
            s = turn.wait_timeout(s, left).unwrap().0;
        }
    }

    /// Keeps `conn`, just opened to `key`, as the origin's HTTP/2
    /// connection, or hands back the one another request opened first
    /// (closing `conn`).
    pub fn adopt(&self, key: &Key, conn: h2::Conn) -> Arc<h2::Conn> {
        let mut s = self.lock();
        if s.known_h2.len() >= MAX_KNOWN_H2 && !s.known_h2.contains(key) {
            s.known_h2.clear();
        }
        s.known_h2.insert(key.clone());
        if let Some(c) = s.h2.get(key).filter(|c| c.usable()) {
            let c = c.clone();
            drop(s);
            conn.close();
            return c;
        }
        let conn = Arc::new(conn);
        s.h2.insert(key.clone(), conn.clone());
        conn
    }

    /// `key`'s server no longer chose HTTP/2.
    pub fn forget(&self, key: &Key) {
        self.lock().known_h2.remove(key);
    }

    /// Takes a slot for `key`, after every request that came before it for
    /// the same origin, and the most recently idled live connection to it,
    /// if any. The wait ends only with a slot, the deadline or `cancel`.
    pub fn checkout(
        &self,
        key: &Key,
        deadline: Instant,
        cancel: Option<&Cancel>,
    ) -> Result<(Slot<'_>, Option<Stream>), NetError> {
        let mut s = self.lock();
        if !s.has_room(key, self.limits.per_origin) || s.queues.contains_key(key) {
            drop(s);
            s = self.wait_turn(key, deadline, cancel)?;
        }
        *s.active.entry(key.clone()).or_default() += 1;
        let slot = Slot { pool: self, key: key.clone() };
        let mut found = None;
        let mut closed = Vec::new();
        if let Some(list) = s.idle.get_mut(key) {
            while let Some((stream, since)) = list.pop() {
                if since.elapsed() < self.limits.idle_timeout && !stream.is_stale() {
                    found = Some(stream);
                    break;
                }
                closed.push(stream);
            }
            if list.is_empty() {
                s.idle.remove(key);
            }
        }
        s.idle_count -= closed.len() + usize::from(found.is_some());
        drop(s);
        drop(closed);
        Ok((slot, found))
    }

    /// Queues for `key` and returns the lock once this request is at the
    /// front and a slot is free, out of the queue again.
    fn wait_turn(&self, key: &Key, deadline: Instant, cancel: Option<&Cancel>) -> Result<MutexGuard<'_, State>, NetError> {
        let shared: Weak<dyn Wake> = Arc::downgrade(&self.shared) as Weak<Shared>;
        let _woken = cancel.map(|c| c.wake_on_cancel(shared));
        let mut s = self.lock();
        let queued = s.queues.get(key).map_or(0, VecDeque::len);
        if queued >= self.limits.max_queued {
            let (host, port) = (&key.host, key.port);
            return Err(NetError::Refused(format!("{queued} requests already wait for a connection to {host}:{port}")));
        }
        let turn = Arc::new(Condvar::new());
        s.queues.entry(key.clone()).or_default().push_back(turn.clone());
        loop {
            if cancel.is_some_and(Cancel::is_cancelled) {
                s.leave(key, &turn);
                return Err(NetError::Cancelled);
            }
            let front = s.queues.get(key).and_then(VecDeque::front).is_some_and(|f| Arc::ptr_eq(f, &turn));
            if front && s.has_room(key, self.limits.per_origin) {
                s.leave(key, &turn);
                return Ok(s);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                s.leave(key, &turn);
                return Err(NetError::Deadline);
            }
            s = turn.wait_timeout(s, left).unwrap().0;
        }
    }

    /// Puts a connection that finished an exchange cleanly back as idle.
    pub fn checkin(&self, slot: Slot<'_>, stream: Stream) {
        let mut evicted = Vec::new();
        let mut s = self.lock();
        self.sweep_h2(&mut s);
        let timeout = self.limits.idle_timeout;
        for list in s.idle.values_mut() {
            let (keep, old): (Vec<_>, Vec<_>) = list.drain(..).partition(|(_, t)| t.elapsed() < timeout);
            *list = keep;
            evicted.extend(old.into_iter().map(|(st, _)| st));
        }
        s.idle_count -= evicted.len();
        s.idle.retain(|_, l| !l.is_empty());
        if self.limits.max_idle > 0 {
            while s.idle_count >= self.limits.max_idle {
                let oldest = s
                    .idle
                    .iter()
                    .filter_map(|(k, l)| l.first().map(|(_, t)| (k.clone(), *t)))
                    .min_by_key(|(_, t)| *t)
                    .map(|(k, _)| k);
                let Some(k) = oldest else { break };
                let list = s.idle.get_mut(&k).expect("key just seen");
                evicted.push(list.remove(0).0);
                if list.is_empty() {
                    s.idle.remove(&k);
                }
                s.idle_count -= 1;
            }
            s.idle.entry(slot.key.clone()).or_default().push((stream, Instant::now()));
            s.idle_count += 1;
        } else {
            evicted.push(stream);
        }
        drop(s);
        drop(evicted);
        drop(slot);
    }
}
