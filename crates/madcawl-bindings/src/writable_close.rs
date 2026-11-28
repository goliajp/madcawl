//! A WritableStream's close, abort and erroring, as the Streams
//! Standard has them (`writable.rs`).

use madcawl_js::{Engine, ErrorKind, Owned, Root};

use crate::convert::{Thrown, plain};
use crate::host::DomHost;
use crate::side::SideRef;
use crate::stream_react::Step;
use crate::streams::Entry;
use crate::writable::{ABORT, ABORT_REASON, ABORT_REQUEST, CLOSE_REQUEST, ERROR, SINK, WState};

impl<E: Engine> DomHost<E> {
    pub(crate) fn finish_close(&mut self, e: &mut E, s: SideRef, ok: bool, v: E::Value) -> Result<(), Thrown> {
        self.settle_slot(e, s, CLOSE_REQUEST, ok, v);
        self.ws_mut(s).in_flight_close = false;
        if !ok {
            if self.ws_mut(s).abort_request.take().is_some() {
                self.settle_slot(e, s, ABORT_REQUEST, false, v);
                self.clear_abort_request(e, s);
            }
            return self.deal_with_rejection(e, s, v);
        }
        if self.ws(s).state == WState::Erroring {
            self.clear_slot(e, s, ERROR);
            if self.ws_mut(s).abort_request.take().is_some() {
                self.settle_slot(e, s, ABORT_REQUEST, true, E::undefined());
                self.clear_abort_request(e, s);
            }
        }
        self.ws_mut(s).state = WState::Closed;
        if let Some(w) = self.ws(s).writer {
            self.writer_closed_settle(e, w, true, E::undefined());
        }
        self.notify_pipe(e, self.ws(s).pipe);
        Ok(())
    }

    pub(crate) fn clear_abort_request(&mut self, e: &mut E, s: SideRef) {
        for i in [ABORT_REQUEST, ABORT_REASON] {
            self.clear_slot(e, s, i);
        }
    }

    pub(crate) fn deal_with_rejection(&mut self, e: &mut E, s: SideRef, v: E::Value) -> Result<(), Thrown> {
        if self.ws(s).state == WState::Writable {
            return self.start_erroring(e, s, v);
        }
        self.finish_erroring(e, s)
    }

    pub(crate) fn start_erroring(&mut self, e: &mut E, s: SideRef, reason: E::Value) -> Result<(), Thrown> {
        self.ws_mut(s).state = WState::Erroring;
        self.put_slot(e, s, ERROR, reason);
        if let Some(w) = self.ws(s).writer {
            self.writer_ready_rejected(e, w, reason)?;
        }
        let x = self.ws(s);
        if !(x.in_flight_write || x.in_flight_close) && x.started {
            self.finish_erroring(e, s)?;
        }
        self.notify_pipe(e, self.ws(s).pipe);
        Ok(())
    }

    pub(crate) fn finish_erroring(&mut self, e: &mut E, s: SideRef) -> Result<(), Thrown> {
        self.ws_mut(s).state = WState::Errored;
        for mut q in std::mem::take(&mut self.sv_mut(s).queue) {
            q.value.clear(e);
        }
        self.ws_mut(s).queue_total = 0.0;
        let err = self.slot(s, ERROR);
        for mut q in std::mem::take(&mut self.sv_mut(s).requests) {
            if let Some(f) = q.reject.get() {
                let out = e.call(self, f, E::undefined(), &[err]);
                self.drop_result(e, out);
            }
            q.resolve.clear(e);
            q.reject.clear(e);
        }
        self.notify_pipe(e, self.ws(s).pipe);
        let Some(was_erroring) = self.ws_mut(s).abort_request.take() else {
            self.reject_close_and_closed(e, s);
            return Ok(());
        };
        if was_erroring {
            self.settle_slot(e, s, ABORT_REQUEST, false, err);
            self.clear_abort_request(e, s);
            self.reject_close_and_closed(e, s);
            return Ok(());
        }
        let resolve = self.take_slot(e, s, ABORT_REQUEST + 1);
        let reject = self.take_slot(e, s, ABORT_REQUEST + 2);
        let reason = self.take_slot(e, s, ABORT_REASON);
        self.clear_slot(e, s, ABORT_REQUEST);
        let f = self.slot(s, ABORT);
        let sink = self.slot(s, SINK);
        let outcome = if f == E::undefined() { Ok(Ok(plain::<E>(E::undefined()))) } else { self.call_script(e, f, sink, &[reason.get()]) };
        e.release(reason);
        self.clear_sink(e, s);
        self.react(e, (Some(s), 0), Step::Abort, outcome?, Some((Root::new(resolve), Root::new(reject))))
    }

    pub(crate) fn reject_close_and_closed(&mut self, e: &mut E, s: SideRef) {
        let err = self.slot(s, ERROR);
        if self.ws(s).close_request {
            self.settle_slot(e, s, CLOSE_REQUEST, false, err);
            self.ws_mut(s).close_request = false;
        }
        if let Some(w) = self.ws(s).writer {
            self.writer_closed_settle(e, w, false, err);
        }
    }

    /// WritableStreamAbort: a promise of `s`'s realm.
    pub(crate) fn writable_abort(&mut self, e: &mut E, s: SideRef, reason: E::Value) -> Result<Owned<E::Value>, Thrown> {
        let realm = self.stream_realm(s);
        let state = self.ws(s).state;
        if matches!(state, WState::Closed | WState::Errored) {
            return self.settled_promise(e, realm, true, E::undefined());
        }
        if self.ws(s).abort_request.is_some() {
            return Ok(e.retain(self.slot(s, ABORT_REQUEST)));
        }
        let was_erroring = state == WState::Erroring;
        let reason = if was_erroring { E::undefined() } else { reason };
        self.pending_promise(e, s, ABORT_REQUEST)?;
        self.put_slot(e, s, ABORT_REASON, reason);
        self.ws_mut(s).abort_request = Some(was_erroring);
        if !was_erroring {
            self.start_erroring(e, s, reason)?;
        }
        Ok(e.retain(self.slot(s, ABORT_REQUEST)))
    }

    /// WritableStreamClose: a promise of `s`'s realm.
    pub(crate) fn writable_close(&mut self, e: &mut E, s: SideRef) -> Result<Owned<E::Value>, Thrown> {
        let realm = self.stream_realm(s);
        if matches!(self.ws(s).state, WState::Closed | WState::Errored) {
            let x = self.error_value(e, ErrorKind::Type, "the stream is closed or errored");
            let p = self.settled_promise(e, realm, false, x.get());
            e.release(x);
            return p;
        }
        self.pending_promise(e, s, CLOSE_REQUEST)?;
        let p = e.retain(self.slot(s, CLOSE_REQUEST));
        self.clear_slot(e, s, CLOSE_REQUEST);
        self.ws_mut(s).close_request = true;
        if let Some(w) = self.ws(s).writer
            && self.ws(s).backpressure
            && self.ws(s).state == WState::Writable
        {
            self.writer_ready_backpressure(e, w, false);
        }
        let value = madcawl_js::Member::empty();
        self.sv_mut(s).queue.push_back(Entry { value, size: 0.0, close: true });
        self.advance_queue(e, s)?;
        self.notify_pipe(e, self.ws(s).pipe);
        Ok(p)
    }
}
