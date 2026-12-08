//! Which protocol a request to an origin takes. A TLS origin whose
//! protocol is not known yet gets one connection first, the requests
//! after it waiting for its ALPN: HTTP/2 serves them all on it, HTTP/1.1
//! lets them open their own. The origin's HTTP/2 connection, once there,
//! takes every request, the ones queued for an HTTP/1.1 slot included.

use super::state::Opener;
use super::{Key, Pool};
use crate::error::NetError;
use crate::h2;
use crate::sock::Cancel;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar};
use std::time::Instant;

/// How a request reaches its origin.
pub enum Route<'a> {
    /// over this HTTP/2 connection
    H2(h2::Held),
    /// the origin's protocol is not known, or was HTTP/2 and it has no
    /// connection: this request opens one while the others wait (see
    /// `adopt`, `learn` and `Opening::failed`)
    Open(Opening<'a>),
    /// HTTP/1.1, through `checkout`
    H1,
}

/// The claim of the request opening an origin's first connection; the
/// requests waiting for it go on when it drops.
pub struct Opening<'a> {
    pool: &'a Pool,
    key: Key,
    opener: Arc<Opener>,
}

impl Opening<'_> {
    /// The connection could not be opened: the requests waiting for it
    /// open their own.
    pub fn failed(self) {
        self.opener.failed.store(true, Ordering::SeqCst);
    }
}

impl Drop for Opening<'_> {
    fn drop(&mut self) {
        let mut s = self.pool.lock();
        if s.opening.get(&self.key).is_some_and(|o| Arc::ptr_eq(o, &self.opener)) {
            s.opening.remove(&self.key);
        }
        self.opener.cv.notify_all();
        s.wake_room();
    }
}

impl Pool {
    /// Where a request to `key` goes; waits while another request opens
    /// the origin's first connection, or for room for a new one.
    pub fn route(&self, key: &Key, deadline: Instant, cancel: Option<&Cancel>) -> Result<Route<'_>, NetError> {
        let _woken = self.woken(cancel);
        let mut gone = Vec::new();
        let mut s = self.lock();
        let mut waited: Option<Arc<Opener>> = None;
        let room = Arc::new(Condvar::new());
        let route = loop {
            s.sweep_h2(self.limits().idle_timeout);
            if let Some(c) = s.h2.get(key) {
                break Ok(Route::H2(h2::Conn::hold(c)));
            }
            let first = key.tls && s.known.get(key) != Some(&false) && !s.idle.contains_key(key);
            if !first || waited.as_ref().is_some_and(|o| o.failed.load(Ordering::SeqCst)) {
                break Ok(Route::H1);
            }
            let existing = s.opening.get(key).cloned();
            let cv = match existing {
                Some(o) => {
                    waited = Some(o.clone());
                    o
                }
                None if s.make_room(self.limits().max_total, &mut gone) => {
                    let opener = Arc::new(Opener::default());
                    s.opening.insert(key.clone(), opener.clone());
                    break Ok(Route::Open(Opening { pool: self, key: key.clone(), opener }));
                }
                None => {
                    if !s.room.iter().any(|t| Arc::ptr_eq(t, &room)) {
                        s.room.push(room.clone());
                    }
                    waited = None;
                    let left = deadline.saturating_duration_since(Instant::now());
                    if cancel.is_some_and(Cancel::is_cancelled) || left.is_zero() {
                        break Err(if left.is_zero() { NetError::Deadline } else { NetError::Cancelled });
                    }
                    s = room.wait_timeout(s, left).unwrap().0;
                    continue;
                }
            };
            if cancel.is_some_and(Cancel::is_cancelled) {
                break Err(NetError::Cancelled);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break Err(NetError::Deadline);
            }
            s = cv.cv.wait_timeout(s, left).unwrap().0;
        };
        s.room.retain(|t| !Arc::ptr_eq(t, &room));
        drop(s);
        drop(gone);
        route
    }

    /// Keeps `conn`, just opened to `key`, as the origin's HTTP/2
    /// connection, unless another request opened one first (`conn`
    /// closes) or `conn` takes no streams already. The requests queued for
    /// an HTTP/1.1 slot to the origin go to it.
    pub fn adopt(&self, key: &Key, conn: h2::Conn) {
        let mut s = self.lock();
        s.learn(key, true);
        if s.h2.get(key).is_some_and(|c| c.usable()) {
            drop(s);
            conn.close();
            return;
        }
        // before `drain` looks at whether it ended: an end after that
        // look reaches `h2_changed`
        let shared = Arc::downgrade(&self.shared);
        conn.on_change(Arc::new(move || {
            if let Some(sh) = shared.upgrade() {
                sh.h2_changed();
            }
        }));
        let conn = Arc::new(conn);
        if !conn.usable() {
            // a GOAWAY or a failure came already: routed to, it would only
            // send its requests elsewhere
            s.drain(conn);
            return;
        }
        if let Some(old) = s.h2.insert(key.clone(), conn.clone()) {
            s.drain(old);
        }
        for turn in s.queues.get(key).into_iter().flatten() {
            turn.notify_one();
        }
    }

    /// What `key`'s server chose: true for HTTP/2.
    pub fn learn(&self, key: &Key, h2: bool) {
        self.lock().learn(key, h2);
    }
}
