//! What the pool holds under its lock, and the bounds on it: the
//! connections of all origins together (`max_total`), and the idle ones
//! among them, HTTP/1.1 and HTTP/2 alike (`max_idle`); when either is
//! reached the least recently used idle connection closes.

use super::Key;
use crate::h2;
use crate::stream::Stream;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Condvar};
use std::time::{Duration, Instant};

/// The request opening an origin's first connection, and what the others
/// to the origin wait on meanwhile.
#[derive(Default)]
pub(super) struct Opener {
    pub cv: Condvar,
    /// the opening failed: the requests that waited on it open their own
    /// connections at once, as HTTP/1.1 ones would
    pub failed: AtomicBool,
}

#[derive(Default)]
pub(super) struct State {
    pub idle: HashMap<Key, Vec<(Stream, Instant)>>,
    pub idle_count: usize,
    pub active: HashMap<Key, usize>,
    pub active_count: usize,
    /// each waiter's own condvar, front first: only the front may take a
    /// slot, so only it is woken when one frees
    pub queues: HashMap<Key, VecDeque<Arc<Condvar>>>,
    pub h2: HashMap<Key, Arc<h2::Conn>>,
    /// HTTP/2 connections that take no new streams but still carry open
    /// ones; they count towards `max_total` until their I/O ends
    pub draining: Vec<Arc<h2::Conn>>,
    /// what each origin's server chose the last time: true for HTTP/2
    pub known: HashMap<Key, bool>,
    /// origins whose first connection one request is opening
    pub opening: HashMap<Key, Arc<Opener>>,
    /// requests waiting for room under `max_total`, front first: room
    /// goes to them in arrival order
    pub room: VecDeque<Arc<Condvar>>,
}

/// Origins whose protocol is remembered; past it the memory starts over.
const MAX_KNOWN: usize = 256;

impl State {
    pub fn has_room(&self, key: &Key, per_origin: usize) -> bool {
        self.active.get(key).copied().unwrap_or(0) < per_origin
    }

    pub fn wake_front(&self, key: &Key) {
        if let Some(front) = self.queues.get(key).and_then(VecDeque::front) {
            front.notify_one();
        }
    }

    pub fn leave(&mut self, key: &Key, turn: &Arc<Condvar>) {
        let Some(q) = self.queues.get_mut(key) else { return };
        q.retain(|t| !Arc::ptr_eq(t, turn));
        if q.is_empty() {
            self.queues.remove(key);
        }
        self.wake_front(key);
    }

    pub fn learn(&mut self, key: &Key, h2: bool) {
        if self.known.len() >= MAX_KNOWN && !self.known.contains_key(key) {
            self.known.clear();
        }
        self.known.insert(key.clone(), h2);
    }

    /// Connections open or being opened: those in use (a slot each), the
    /// idle ones, the HTTP/2 ones, draining or not, and the first ones
    /// being opened.
    pub fn total(&self) -> usize {
        self.active_count + self.idle_count + self.h2.len() + self.draining.len() + self.opening.len()
    }

    /// Closes `c`, which takes no new streams, keeping it counted until
    /// its open streams are done and it ends.
    pub fn drain(&mut self, c: Arc<h2::Conn>) {
        c.close();
        if !c.ended() {
            self.draining.push(c);
        }
    }

    pub fn wake_room(&self) {
        self.room.iter().for_each(|t| t.notify_one());
    }

    pub fn h2_usable(&self, key: &Key) -> bool {
        self.h2.get(key).is_some_and(|c| c.usable())
    }

    /// Moves the HTTP/2 connections that take no new streams to
    /// `draining`, drops the draining ones that ended, and closes the ones
    /// idle for `timeout`.
    pub fn sweep_h2(&mut self, timeout: Duration) {
        let before = self.total();
        let mut unusable = Vec::new();
        self.h2.retain(|_, c| {
            if c.idle_for().is_some_and(|d| d >= timeout) {
                c.close();
                return false;
            }
            if !c.usable() {
                unusable.push(c.clone());
                return false;
            }
            true
        });
        unusable.into_iter().for_each(|c| self.drain(c));
        self.draining.retain(|c| !c.ended());
        if self.total() < before {
            self.wake_room();
        }
    }

    fn idle_total(&self) -> usize {
        self.idle_count + self.h2.values().filter(|c| c.idle_for().is_some()).count()
    }

    /// Closes the idle connection used least recently, HTTP/1.1 or
    /// HTTP/2; false when none is idle.
    fn evict_lru(&mut self, gone: &mut Vec<Stream>) -> bool {
        let now = Instant::now();
        let h1 = self.idle.iter().filter_map(|(k, l)| l.first().map(|(_, t)| (k.clone(), *t))).min_by_key(|(_, t)| *t);
        let h2 = self
            .h2
            .iter()
            .filter_map(|(k, c)| c.idle_for().map(|d| (k.clone(), now.checked_sub(d).unwrap_or(now))))
            .min_by_key(|(_, t)| *t);
        let h1_first = match (&h1, &h2) {
            (None, None) => return false,
            (Some((_, t1)), Some((_, t2))) => t1 <= t2,
            (h1, _) => h1.is_some(),
        };
        if h1_first {
            let k = h1.expect("h1 is the older").0;
            let list = self.idle.get_mut(&k).expect("key just seen");
            gone.push(list.remove(0).0);
            if list.is_empty() {
                self.idle.remove(&k);
            }
            self.idle_count -= 1;
        } else if let Some(c) = self.h2.remove(&h2.expect("h2 is the older").0) {
            c.close();
        }
        true
    }

    /// Closes idle connections, least recently used first, until `extra`
    /// more fit under `max_idle` or none is idle.
    pub fn trim_idle(&mut self, max_idle: usize, extra: usize, gone: &mut Vec<Stream>) {
        while self.idle_total() + extra > max_idle && self.evict_lru(gone) {}
    }

    /// Whether one more connection fits under `max_total`, closing the
    /// least recently used idle one if that makes it fit.
    fn make_room(&mut self, max_total: usize, gone: &mut Vec<Stream>) -> bool {
        self.total() < max_total || self.evict_lru(gone)
    }

    /// Whether the request waiting on `turn` may open a connection now:
    /// when no request that waited for room before it still waits and
    /// `make_room` makes it fit. Otherwise it waits for room behind the
    /// others, if it did not already.
    pub fn take_room(&mut self, turn: &Arc<Condvar>, max_total: usize, gone: &mut Vec<Stream>) -> bool {
        let first = self.room.front().is_none_or(|f| Arc::ptr_eq(f, turn));
        if first && self.make_room(max_total, gone) {
            self.leave_room(turn);
            return true;
        }
        if !self.room.iter().any(|t| Arc::ptr_eq(t, turn)) {
            self.room.push_back(turn.clone());
        }
        false
    }

    /// `turn` waits for room no more; the next waiter may take it.
    pub fn leave_room(&mut self, turn: &Arc<Condvar>) {
        let was_first = self.room.front().is_some_and(|f| Arc::ptr_eq(f, turn));
        self.room.retain(|t| !Arc::ptr_eq(t, turn));
        if was_first {
            self.wake_room();
        }
    }
}
