//! One request on a connection: it waits for a stream in arrival order,
//! then for its head and body, within the per-read timeout and its
//! deadline.

use super::core::Cut;
use super::{Conn, Exchange, Failure, MAX_QUEUED, Shared, State, fatal, idempotent};
use crate::error::NetError;
use crate::http1::{BodySink, RawResponse};
use crate::sock::Wake;
use std::sync::{Arc, Condvar, PoisonError, Weak};
use std::time::Instant;

impl Conn {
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
                        // a sink that has a head takes no second one
                        return Err(Failure { error, retry: head.is_none() });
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
        let idle = s.core.is_idle().then(|| s.on_change.clone()).flatten();
        s.notify();
        drop(s);
        self.shared.kick();
        if let Some(f) = idle {
            f();
        }
    }
}

