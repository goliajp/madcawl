//! WritableStreamDefaultWriter: its ready and closed promises, and the
//! writes, closes and aborts it asks of its stream.

use madcawl_js::{Engine, ErrorKind, Owned};

use crate::convert::{Thrown, throw};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};
use crate::writable::{ERROR, SIZE, WRITER, WState};

/// A writer's members: its stream's wrapper while it has one, and its
/// ready and closed promises, each with its resolving functions.
const STREAM: usize = 0;
const READY: usize = 1;
const CLOSED: usize = 4;

impl<E: Engine> DomHost<E> {
    pub(crate) fn writer_stream(&self, w: SideRef) -> Option<SideRef> {
        match &self.sides.get(w).data {
            SideData::WritableWriter(s) => *s,
            _ => unreachable!("a WritableStreamDefaultWriter's side object"),
        }
    }

    /// AcquireWritableStreamDefaultWriter: a new writer of `realm` for
    /// `s`, which must not be locked.
    pub(crate) fn acquire_writer(&mut self, e: &mut E, realm: E::Realm, s: SideRef) -> Result<SideRef, Thrown> {
        if self.ws(s).writer.is_some() {
            return Err(throw(e, ErrorKind::Type, "the stream is locked to a writer"));
        }
        let (w, ww) = self.new_stream_object(e, realm, SideData::WritableWriter(Some(s)), 7);
        self.ws_mut(s).writer = Some(w);
        self.put_slot(e, s, WRITER, ww.get());
        e.release(ww);
        if let Some(sw) = self.live_side_wrapper(e, s) {
            self.put_slot(e, w, STREAM, sw.get());
            e.release(sw);
        }
        let err = self.slot(s, ERROR);
        match self.ws(s).state {
            WState::Writable => {
                self.pending_promise(e, w, READY)?;
                if self.close_queued_or_in_flight(s) || !self.ws(s).backpressure {
                    self.settle_slot(e, w, READY, true, E::undefined());
                }
                self.pending_promise(e, w, CLOSED)?;
            }
            WState::Erroring => {
                self.rejected_slot(e, w, READY, err)?;
                self.pending_promise(e, w, CLOSED)?;
            }
            WState::Closed => {
                for p in [READY, CLOSED] {
                    self.pending_promise(e, w, p)?;
                    self.settle_slot(e, w, p, true, E::undefined());
                }
            }
            WState::Errored => {
                self.rejected_slot(e, w, READY, err)?;
                self.rejected_slot(e, w, CLOSED, err)?;
            }
        }
        Ok(w)
    }

    pub(crate) fn writer_promise(&mut self, e: &mut E, w: SideRef, closed: bool) -> Owned<E::Value> {
        e.retain(self.slot(w, if closed { CLOSED } else { READY }))
    }

    /// The writer's ready promise as backpressure turns on (a new
    /// pending one) or off (resolved).
    pub(crate) fn writer_ready_backpressure(&mut self, e: &mut E, w: SideRef, bp: bool) {
        if bp {
            let _halted = self.pending_promise(e, w, READY);
        } else {
            self.settle_slot(e, w, READY, true, E::undefined());
        }
    }

    /// WritableStreamDefaultWriterEnsureReadyPromiseRejected.
    pub(crate) fn writer_ready_rejected(&mut self, e: &mut E, w: SideRef, v: E::Value) -> Result<(), Thrown> {
        self.ensure_rejected(e, w, READY, v)
    }

    fn ensure_rejected(&mut self, e: &mut E, w: SideRef, p: usize, v: E::Value) -> Result<(), Thrown> {
        if self.is_pending(w, p) {
            self.settle_slot(e, w, p, false, v);
            let promise = self.slot(w, p);
            self.mark_handled(e, self.stream_realm(w), promise);
            return Ok(());
        }
        self.rejected_slot(e, w, p, v)
    }

    /// The writer's closed promise as its stream closes or errors.
    pub(crate) fn writer_closed_settle(&mut self, e: &mut E, w: SideRef, ok: bool, v: E::Value) {
        self.settle_slot(e, w, CLOSED, ok, v);
        if !ok {
            let p = self.slot(w, CLOSED);
            self.mark_handled(e, self.stream_realm(w), p);
        }
    }

    /// WritableStreamDefaultWriterRelease.
    pub(crate) fn writer_release(&mut self, e: &mut E, w: SideRef) -> Result<(), Thrown> {
        let Some(s) = self.writer_stream(w) else { return Ok(()) };
        let x = self.error_value(e, ErrorKind::Type, "the writer was released");
        let r = self.ensure_rejected(e, w, READY, x.get()).and_then(|()| self.ensure_rejected(e, w, CLOSED, x.get()));
        e.release(x);
        self.ws_mut(s).writer = None;
        if let SideData::WritableWriter(x) = &mut self.sides.get_mut(w).data {
            *x = None;
        }
        self.clear_slot(e, s, WRITER);
        self.clear_slot(e, w, STREAM);
        r
    }

    fn rejected_promise(&mut self, e: &mut E, realm: E::Realm, v: Result<E::Value, &str>) -> Result<Owned<E::Value>, Thrown> {
        match v {
            Ok(v) => self.settled_promise(e, realm, false, v),
            Err(why) => {
                let x = self.error_value(e, ErrorKind::Type, why);
                let p = self.settled_promise(e, realm, false, x.get());
                e.release(x);
                p
            }
        }
    }

    /// WritableStreamDefaultWriterWrite: a promise of the writer's realm.
    pub(crate) fn writer_write(&mut self, e: &mut E, w: SideRef, chunk: E::Value) -> Result<Owned<E::Value>, Thrown> {
        let realm = self.stream_realm(w);
        let Some(s) = self.writer_stream(w) else { return self.rejected_promise(e, realm, Err("the writer is released")) };
        let f = self.slot(s, SIZE);
        let mut size = 1.0;
        if f != E::undefined() {
            let n = match self.call_script(e, f, E::undefined(), &[chunk])? {
                Ok(v) => {
                    let n = e.to_number(self, v.get());
                    e.release(v);
                    match n {
                        Some(n) => Ok(n),
                        None => Err(e.take_exception().ok_or(Thrown)?),
                    }
                }
                Err(x) => Err(x),
            };
            match n {
                Ok(n) => size = n,
                Err(x) => {
                    let r = self.writable_controller_error(e, s, x.get());
                    e.release(x);
                    r?;
                }
            }
        }
        if self.writer_stream(w) != Some(s) {
            return self.rejected_promise(e, realm, Err("the writer was released"));
        }
        let err = self.slot(s, ERROR);
        match self.ws(s).state {
            WState::Errored | WState::Erroring => return self.rejected_promise(e, realm, Ok(err)),
            WState::Closed => return self.rejected_promise(e, realm, Err("the stream is closed")),
            WState::Writable if self.close_queued_or_in_flight(s) => return self.rejected_promise(e, realm, Err("the stream is closing")),
            WState::Writable => {}
        }
        let d = e.new_promise(realm).ok_or(Thrown)?;
        let r = self.writable_write(e, s, chunk, Ok(size), (d.resolve.get(), d.reject.get()));
        e.release(d.resolve);
        e.release(d.reject);
        match r {
            Ok(()) => Ok(d.promise),
            Err(t) => {
                e.release(d.promise);
                Err(t)
            }
        }
    }

    /// `close()` of writer `w`.
    pub(crate) fn writer_close(&mut self, e: &mut E, w: SideRef) -> Result<Owned<E::Value>, Thrown> {
        let realm = self.stream_realm(w);
        match self.writer_stream(w) {
            None => self.rejected_promise(e, realm, Err("the writer is released")),
            Some(s) if self.close_queued_or_in_flight(s) => self.rejected_promise(e, realm, Err("the stream is closing")),
            Some(s) => self.writable_close(e, s),
        }
    }

    /// WritableStreamDefaultWriterCloseWithErrorPropagation.
    pub(crate) fn writer_close_propagating(&mut self, e: &mut E, w: SideRef) -> Result<Owned<E::Value>, Thrown> {
        let s = self.writer_stream(w).expect("a writer with a stream");
        let realm = self.stream_realm(w);
        let state = self.ws(s).state;
        if self.close_queued_or_in_flight(s) || state == WState::Closed {
            return self.settled_promise(e, realm, true, E::undefined());
        }
        if state == WState::Errored {
            let err = self.slot(s, ERROR);
            return self.settled_promise(e, realm, false, err);
        }
        self.writable_close(e, s)
    }

    pub(crate) fn writer_abort(&mut self, e: &mut E, w: SideRef, reason: E::Value) -> Result<Owned<E::Value>, Thrown> {
        let realm = self.stream_realm(w);
        match self.writer_stream(w) {
            None => self.rejected_promise(e, realm, Err("the writer is released")),
            Some(s) => self.writable_abort(e, s, reason),
        }
    }

    /// `desiredSize`: `None` for null.
    pub(crate) fn writer_desired_size(&mut self, e: &mut E, w: SideRef) -> Result<Option<f64>, Thrown> {
        let Some(s) = self.writer_stream(w) else { return Err(throw(e, ErrorKind::Type, "the writer is released")) };
        Ok(match self.ws(s).state {
            WState::Errored | WState::Erroring => None,
            WState::Closed => Some(0.0),
            WState::Writable => Some(self.writable_desired_size(s)),
        })
    }
}
