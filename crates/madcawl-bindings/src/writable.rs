//! WritableStream with its default controller, as the Streams Standard
//! has it: writes queued and handed to the underlying sink one at a
//! time, close and abort requests, erroring. The controller's `signal`
//! is not bound yet. The controller's queue and algorithms are kept on
//! the stream (`streams.rs`); close, abort and erroring are in
//! `writable_close.rs`, the default writer in `writable_writer.rs`.

use madcawl_js::{Engine, ErrorKind, Owned};

use crate::convert::{Thrown, plain};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};
use crate::stream_react::Step;
use crate::streams::Entry;

/// The stream's members: the sink and its algorithms, the stored error,
/// the wrappers of its controller and writer, the in-flight write's and
/// the close request's resolving functions (at 1 and 2 past their
/// index), and the pending abort request's promise, its resolving
/// functions and its reason.
pub(crate) const SINK: usize = 0;
const WRITE: usize = 1;
const CLOSE: usize = 2;
pub(crate) const ABORT: usize = 3;
pub(crate) const SIZE: usize = 4;
pub(crate) const ERROR: usize = 5;
const CONTROLLER: usize = 6;
pub(crate) const WRITER: usize = 7;
const IN_FLIGHT: usize = 8;
pub(crate) const CLOSE_REQUEST: usize = 11;
pub(crate) const ABORT_REQUEST: usize = 14;
pub(crate) const ABORT_REASON: usize = 17;
const SLOTS: usize = 18;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WState {
    Writable,
    Erroring,
    Errored,
    Closed,
}

pub(crate) struct WritableState {
    pub state: WState,
    pub writer: Option<SideRef>,
    pub backpressure: bool,
    pub(crate) in_flight_write: bool,
    pub(crate) close_request: bool,
    pub(crate) in_flight_close: bool,
    /// A pending abort request, and whether the stream was erroring when it came.
    pub(crate) abort_request: Option<bool>,
    pub(crate) started: bool,
    pub queue_total: f64,
    hwm: f64,
    /// The pipe writing to it, which hears of its changes (`pipe.rs`).
    pub pipe: Option<u64>,
}

impl<E: Engine> DomHost<E> {
    pub(crate) fn ws(&self, s: SideRef) -> &WritableState {
        match &self.sides.get(s).data {
            SideData::Writable(x) => x,
            _ => unreachable!("a WritableStream's side object"),
        }
    }

    pub(crate) fn ws_mut(&mut self, s: SideRef) -> &mut WritableState {
        match &mut self.sides.get_mut(s).data {
            SideData::Writable(x) => x,
            _ => unreachable!("a WritableStream's side object"),
        }
    }

    pub(crate) fn sink_stream(&self, c: SideRef) -> SideRef {
        match &self.sides.get(c).data {
            SideData::WritableController(s) => *s,
            _ => unreachable!("a WritableStreamDefaultController's side object"),
        }
    }

    /// A new WritableStream of `realm` over `sink` (undefined for none),
    /// queuing by `strategy`; its start is called before this returns.
    pub(crate) fn writable_new(&mut self, e: &mut E, realm: E::Realm, sink: E::Value, strategy: E::Value) -> Result<SideRef, Thrown> {
        let names = ["abort", "close", "start", "type", "write"];
        let ty = |t: Option<&str>| t.map(|_| (ErrorKind::Range, "the underlying sink's type is not undefined"));
        let mut p = crate::stream_setup::parts(e, self, (sink, strategy), &names, "the underlying sink", ty)?;
        let (abort, close, start, write) = (p.methods.take(0), p.methods.take(1), p.methods.take(2), p.methods.take(4));
        p.methods.release(e);
        let state = WritableState {
            state: WState::Writable, writer: None, backpressure: false, in_flight_write: false, close_request: false,
            in_flight_close: false, abort_request: None, started: false, queue_total: 0.0, hwm: p.hwm, pipe: None,
        };
        let set = crate::stream_setup::SetUp {
            stream: (SideData::Writable(Box::new(state)), SLOTS),
            controller: SideData::WritableController(SideRef::NONE),
            slots: (SINK, CONTROLLER),
            members: vec![(WRITE, write), (CLOSE, close), (ABORT, abort), (SIZE, p.size)],
            step: Step::WritableStart,
        };
        self.set_up_stream(e, realm, p.under, set, start, |h, e, s, c| {
            h.sides.get_mut(c).data = SideData::WritableController(s);
            let bp = h.backpressure(s);
            h.update_backpressure(e, s, bp);
        })
    }

    /// A start, write, close or abort promise of stream `s` settled.
    pub(crate) fn writable_settled(&mut self, e: &mut E, s: SideRef, step: Step, ok: bool, v: E::Value) -> Result<(), Thrown> {
        match (step, ok) {
            (Step::WritableStart, _) => {
                self.ws_mut(s).started = true;
                if ok { self.advance_queue(e, s)? } else { self.deal_with_rejection(e, s, v)? }
            }
            (Step::Write, true) => {
                self.settle_slot(e, s, IN_FLIGHT, true, E::undefined());
                self.ws_mut(s).in_flight_write = false;
                let state = self.ws(s).state;
                // the queue is empty only once the stream's wrapper died
                if let Some(mut q) = self.sv_mut(s).queue.pop_front() {
                    q.value.clear(e);
                    let x = self.ws_mut(s);
                    x.queue_total = (x.queue_total - q.size).max(0.0);
                }
                if !self.close_queued_or_in_flight(s) && state == WState::Writable {
                    let bp = self.backpressure(s);
                    self.update_backpressure(e, s, bp);
                }
                self.advance_queue(e, s)?;
                self.notify_pipe(e, self.ws(s).pipe);
            }
            (Step::Write, false) => {
                if self.ws(s).state == WState::Writable {
                    self.clear_sink(e, s);
                }
                self.settle_slot(e, s, IN_FLIGHT, false, v);
                self.ws_mut(s).in_flight_write = false;
                self.deal_with_rejection(e, s, v)?;
                self.notify_pipe(e, self.ws(s).pipe);
            }
            (Step::Close, _) => self.finish_close(e, s, ok, v)?,
            (Step::Abort, _) => self.reject_close_and_closed(e, s),
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn writable_desired_size(&self, s: SideRef) -> f64 {
        let x = self.ws(s);
        x.hwm - x.queue_total
    }

    fn backpressure(&self, s: SideRef) -> bool {
        self.writable_desired_size(s) <= 0.0
    }

    /// A write was asked for that the sink has not finished.
    pub(crate) fn writes_pending(&self, s: SideRef) -> bool {
        self.ws(s).in_flight_write || self.sv(s).queue.iter().any(|q| !q.close)
    }

    pub(crate) fn close_queued_or_in_flight(&self, s: SideRef) -> bool {
        let x = self.ws(s);
        x.close_request || x.in_flight_close
    }

    fn update_backpressure(&mut self, e: &mut E, s: SideRef, bp: bool) {
        if let Some(w) = self.ws(s).writer
            && bp != self.ws(s).backpressure
        {
            self.writer_ready_backpressure(e, w, bp);
        }
        self.ws_mut(s).backpressure = bp;
        self.notify_pipe(e, self.ws(s).pipe);
    }

    pub(crate) fn clear_sink(&mut self, e: &mut E, s: SideRef) {
        for i in [SINK, WRITE, CLOSE, ABORT, SIZE] {
            self.clear_slot(e, s, i);
        }
    }

    /// WritableStreamDefaultControllerAdvanceQueueIfNeeded.
    pub(crate) fn advance_queue(&mut self, e: &mut E, s: SideRef) -> Result<(), Thrown> {
        let x = self.ws(s);
        if !x.started || x.in_flight_write {
            return Ok(());
        }
        if x.state == WState::Erroring {
            return self.finish_erroring(e, s);
        }
        let Some(front) = self.sv(s).queue.front() else { return Ok(()) };
        let (close, chunk) = (front.close, front.value.get().unwrap_or_else(E::undefined));
        let sink = self.slot(s, SINK);
        if close {
            let x = self.ws_mut(s);
            (x.in_flight_close, x.close_request) = (true, false);
            let mut q = self.sv_mut(s).queue.pop_front().expect("the close sentinel");
            q.value.clear(e);
            let f = self.slot(s, CLOSE);
            let outcome = if f == E::undefined() { Ok(plain::<E>(E::undefined())) } else { self.call_script(e, f, sink, &[])? };
            self.clear_sink(e, s);
            return self.react(e, (Some(s), 0), Step::Close, outcome, None);
        }
        // each chunk queued has its write request, unless the wrapper died
        let Some(q) = self.sv_mut(s).requests.pop_front() else { return Ok(()) };
        self.move_to_slot(e, s, IN_FLIGHT + 1, q.resolve);
        self.move_to_slot(e, s, IN_FLIGHT + 2, q.reject);
        self.ws_mut(s).in_flight_write = true;
        let f = self.slot(s, WRITE);
        let c = self.slot(s, CONTROLLER);
        let outcome = if f == E::undefined() { Ok(plain::<E>(E::undefined())) } else { self.call_script(e, f, sink, &[chunk, c])? };
        self.react(e, (Some(s), 0), Step::Write, outcome, None)
    }

    /// WritableStreamDefaultControllerError when the stream is writable.
    pub(crate) fn writable_controller_error(&mut self, e: &mut E, s: SideRef, v: E::Value) -> Result<(), Thrown> {
        if self.ws(s).state != WState::Writable {
            return Ok(());
        }
        self.clear_sink(e, s);
        self.start_erroring(e, s, v)
    }

    /// WritableStreamDefaultControllerWrite of `chunk`, of `size`, with
    /// its write request's resolving functions.
    pub(crate) fn writable_write(&mut self, e: &mut E, s: SideRef, chunk: E::Value, size: Result<f64, Owned<E::Value>>, fns: (E::Value, E::Value)) -> Result<(), Thrown> {
        let (resolve, reject) = (self.stream_member(e, s, fns.0), self.stream_member(e, s, fns.1));
        self.sv_mut(s).requests.push_back(crate::streams::Request { pipe: None, resolve, reject });
        let size = match size {
            Ok(n) if !n.is_finite() || n < 0.0 => Err(self.error_value(e, ErrorKind::Range, "the chunk's size is not a finite non-negative number")),
            Ok(_) if self.sv(s).queue.len() >= crate::streams::MAX_QUEUE => Err(self.error_value(e, ErrorKind::Range, "the stream's queue is full")),
            other => other,
        };
        let n = match size {
            Ok(n) => n,
            Err(x) => {
                let r = self.writable_controller_error(e, s, x.get());
                e.release(x);
                return r;
            }
        };
        let value = self.stream_member(e, s, chunk);
        self.sv_mut(s).queue.push_back(Entry { value, size: n, close: false });
        self.ws_mut(s).queue_total += n;
        if !self.close_queued_or_in_flight(s) && self.ws(s).state == WState::Writable {
            let bp = self.backpressure(s);
            self.update_backpressure(e, s, bp);
        }
        self.advance_queue(e, s)
    }
}
