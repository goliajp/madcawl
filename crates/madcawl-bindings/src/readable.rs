//! ReadableStream with its default controller, as the Streams Standard
//! has it: the stream, the controller's queue and its pulls. A byte
//! stream (`type: "bytes"`) is not done. The controller's queue and its
//! algorithms are kept on the stream (`streams.rs`). The default reader
//! is in `readable_reader.rs`.

use madcawl_js::{Engine, ErrorKind, Owned};

use crate::convert::{Thrown, throw};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};
use crate::stream_react::Step;
use crate::streams::{Entry, MAX_QUEUE};

/// The stream's members: the underlying source and its algorithms, the
/// stored error, and the wrappers of its controller and reader.
pub(crate) const SOURCE: usize = 0;
const PULL: usize = 1;
const CANCEL: usize = 2;
const SIZE: usize = 3;
pub(crate) const ERROR: usize = 4;
const CONTROLLER: usize = 5;
pub(crate) const READER: usize = 6;
const SLOTS: usize = 7;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Readable,
    Closed,
    Errored,
}

pub(crate) struct ReadableState {
    pub state: State,
    pub disturbed: bool,
    pub reader: Option<SideRef>,
    pub controller: SideRef,
    queue_total: f64,
    started: bool,
    close_requested: bool,
    pull_again: bool,
    pulling: bool,
    hwm: f64,
    /// The pipe reading it, which hears of its changes (`pipe.rs`).
    pub pipe: Option<u64>,
}

impl<E: Engine> DomHost<E> {
    pub(crate) fn rs(&self, s: SideRef) -> &ReadableState {
        match &self.sides.get(s).data {
            SideData::Readable(x) => x,
            _ => unreachable!("a ReadableStream's side object"),
        }
    }

    pub(crate) fn rs_mut(&mut self, s: SideRef) -> &mut ReadableState {
        match &mut self.sides.get_mut(s).data {
            SideData::Readable(x) => x,
            _ => unreachable!("a ReadableStream's side object"),
        }
    }

    /// The stream of controller `c`.
    pub(crate) fn controlled_stream(&self, c: SideRef) -> SideRef {
        match &self.sides.get(c).data {
            SideData::ReadableController(s) => *s,
            _ => unreachable!("a ReadableStreamDefaultController's side object"),
        }
    }

    /// A new ReadableStream of `realm` over `source` (undefined for
    /// none), queuing by `strategy`; its start is called before this
    /// returns, and what it throws is thrown.
    pub(crate) fn readable_new(&mut self, e: &mut E, realm: E::Realm, source: E::Value, strategy: E::Value) -> Result<SideRef, Thrown> {
        let names = ["autoAllocateChunkSize", "cancel", "pull", "start", "type"];
        let ty = |t: Option<&str>| match t {
            None => None,
            Some("bytes") => Some((ErrorKind::Type, "byte streams are not supported yet")),
            Some(_) => Some((ErrorKind::Type, "the underlying source's type is not \"bytes\"")),
        };
        let mut p = crate::stream_setup::parts(e, self, (source, strategy), &names, "the underlying source", ty)?;
        let (cancel, pull, start) = (p.methods.take(1), p.methods.take(2), p.methods.take(3));
        p.methods.release(e);
        let state = ReadableState {
            state: State::Readable, disturbed: false, reader: None, controller: SideRef::NONE, queue_total: 0.0, started: false,
            close_requested: false, pull_again: false, pulling: false, hwm: p.hwm, pipe: None,
        };
        let set = crate::stream_setup::SetUp {
            stream: (SideData::Readable(Box::new(state)), SLOTS),
            controller: SideData::ReadableController(SideRef::NONE),
            slots: (SOURCE, CONTROLLER),
            members: vec![(PULL, pull), (CANCEL, cancel), (SIZE, p.size)],
            step: Step::ReadableStart,
        };
        self.set_up_stream(e, realm, p.under, set, start, |h, _, s, c| {
            h.rs_mut(s).controller = c;
            h.sides.get_mut(c).data = SideData::ReadableController(s);
        })
    }

    /// A start or pull promise of stream `s` settled.
    pub(crate) fn readable_settled(&mut self, e: &mut E, s: SideRef, step: Step, ok: bool, v: E::Value) -> Result<(), Thrown> {
        if !ok {
            self.controller_error(e, s, v);
            return Ok(());
        }
        match step {
            Step::ReadableStart => self.rs_mut(s).started = true,
            _ => {
                let x = self.rs_mut(s);
                x.pulling = false;
                if !std::mem::take(&mut x.pull_again) {
                    return Ok(());
                }
            }
        }
        self.call_pull_if_needed(e, s)
    }

    pub(crate) fn desired_size(&self, s: SideRef) -> Option<f64> {
        let x = self.rs(s);
        match x.state {
            State::Errored => None,
            State::Closed => Some(0.0),
            State::Readable => Some(x.hwm - x.queue_total),
        }
    }

    fn should_call_pull(&self, s: SideRef) -> bool {
        let x = self.rs(s);
        if x.state != State::Readable || x.close_requested || !x.started {
            return false;
        }
        if x.reader.is_some_and(|r| !self.sv(r).requests.is_empty()) {
            return true;
        }
        self.desired_size(s).is_some_and(|d| d > 0.0)
    }

    pub(crate) fn call_pull_if_needed(&mut self, e: &mut E, s: SideRef) -> Result<(), Thrown> {
        if !self.should_call_pull(s) {
            return Ok(());
        }
        let x = self.rs_mut(s);
        if x.pulling {
            x.pull_again = true;
            return Ok(());
        }
        x.pulling = true;
        let pull = self.slot(s, PULL);
        let outcome = if pull == E::undefined() {
            Ok(crate::convert::plain::<E>(E::undefined()))
        } else {
            let (source, c) = (self.slot(s, SOURCE), self.slot(s, CONTROLLER));
            self.call_script(e, pull, source, &[c])?
        };
        self.react(e, (Some(s), 0), Step::Pull, outcome, None)
    }

    fn can_close_or_enqueue(&self, s: SideRef) -> bool {
        let x = self.rs(s);
        !x.close_requested && x.state == State::Readable
    }

    pub(crate) fn controller_close(&mut self, e: &mut E, s: SideRef) -> Result<(), Thrown> {
        if !self.can_close_or_enqueue(s) {
            return Err(throw(e, ErrorKind::Type, "the stream is closed or closing"));
        }
        self.rs_mut(s).close_requested = true;
        if self.sv(s).queue.is_empty() {
            self.clear_algorithms(e, s);
            self.readable_close(e, s);
        }
        Ok(())
    }

    pub(crate) fn controller_enqueue(&mut self, e: &mut E, s: SideRef, chunk: E::Value) -> Result<(), Thrown> {
        if !self.can_close_or_enqueue(s) {
            return Err(throw(e, ErrorKind::Type, "the stream is closed or closing"));
        }
        if self.rs(s).reader.is_some_and(|r| !self.sv(r).requests.is_empty()) {
            self.fulfill_read(e, s, Some(chunk));
            return self.call_pull_if_needed(e, s);
        }
        let size = self.slot(s, SIZE);
        let size = if size == E::undefined() {
            Ok(1.0)
        } else {
            match self.call_script(e, size, E::undefined(), &[chunk])? {
                Ok(v) => {
                    let n = e.to_number(self, v.get());
                    e.release(v);
                    match n {
                        Some(n) => Ok(n),
                        None => Err(e.take_exception().ok_or(Thrown)?),
                    }
                }
                Err(x) => Err(x),
            }
        };
        let size = match size {
            Ok(n) if !n.is_finite() || n < 0.0 => Err(self.error_value(e, ErrorKind::Range, "the chunk's size is not a finite non-negative number")),
            Ok(_) if self.sv(s).queue.len() >= MAX_QUEUE => Err(self.error_value(e, ErrorKind::Range, "the stream's queue is full")),
            other => other,
        };
        let n = match size {
            Ok(n) => n,
            Err(x) => {
                self.controller_error(e, s, x.get());
                return Err(Thrown::rethrow(e, x));
            }
        };
        let value = self.stream_member(e, s, chunk);
        self.sv_mut(s).queue.push_back(Entry { value, size: n, close: false });
        self.rs_mut(s).queue_total += n;
        self.call_pull_if_needed(e, s)
    }

    /// The chunk at the head of the queue, taken out.
    pub(crate) fn dequeue(&mut self, e: &mut E, s: SideRef) -> Owned<E::Value> {
        let mut q = self.sv_mut(s).queue.pop_front().expect("a queued chunk");
        let x = self.rs_mut(s);
        x.queue_total = (x.queue_total - q.size).max(0.0);
        let v = q.value.get().map_or_else(|| crate::convert::plain::<E>(E::undefined()), |v| e.retain(v));
        q.value.clear(e);
        v
    }

    pub(crate) fn reset_queue(&mut self, e: &mut E, s: SideRef) {
        for mut q in std::mem::take(&mut self.sv_mut(s).queue) {
            q.value.clear(e);
        }
        self.rs_mut(s).queue_total = 0.0;
    }

    pub(crate) fn controller_error(&mut self, e: &mut E, s: SideRef, v: E::Value) {
        if self.rs(s).state != State::Readable {
            return;
        }
        self.reset_queue(e, s);
        self.clear_algorithms(e, s);
        self.readable_error(e, s, v);
    }

    fn clear_algorithms(&mut self, e: &mut E, s: SideRef) {
        for i in [SOURCE, PULL, CANCEL, SIZE] {
            self.clear_slot(e, s, i);
        }
    }

    /// The controller's pull steps for read `q` of reader `r`: the chunk
    /// at the head of the queue, or the read kept until one comes.
    pub(crate) fn pull_steps(&mut self, e: &mut E, s: SideRef, r: SideRef, q: crate::streams::Request<E>) -> Result<(), Thrown> {
        if self.sv(s).queue.is_empty() {
            self.sv_mut(r).requests.push_back(q);
            return self.call_pull_if_needed(e, s);
        }
        let chunk = self.dequeue(e, s);
        let pulled = if self.rs(s).close_requested && self.sv(s).queue.is_empty() {
            self.clear_algorithms(e, s);
            self.readable_close(e, s);
            Ok(())
        } else {
            self.call_pull_if_needed(e, s)
        };
        self.end_read(e, r, q, crate::readable_reader::ReadEnd::Chunk(chunk.get()));
        e.release(chunk);
        pulled
    }

    /// ReadableStreamCancel: a promise of the stream's realm that the
    /// source's cancel settles, fulfilled with undefined.
    pub(crate) fn readable_cancel(&mut self, e: &mut E, s: SideRef, reason: E::Value) -> Result<Owned<E::Value>, Thrown> {
        let realm = self.stream_realm(s);
        self.rs_mut(s).disturbed = true;
        match self.rs(s).state {
            State::Closed => return self.settled_promise(e, realm, true, E::undefined()),
            State::Errored => {
                let err = self.slot(s, ERROR);
                return self.settled_promise(e, realm, false, err);
            }
            State::Readable => {}
        }
        self.readable_close(e, s);
        self.reset_queue(e, s);
        let cancel = self.slot(s, CANCEL);
        let outcome = if cancel == E::undefined() {
            Ok(crate::convert::plain::<E>(E::undefined()))
        } else {
            let source = self.slot(s, SOURCE);
            self.call_script(e, cancel, source, &[reason])?
        };
        self.clear_algorithms(e, s);
        let d = e.new_promise(realm).ok_or(Thrown)?;
        let settles = Some((madcawl_js::Root::new(d.resolve), madcawl_js::Root::new(d.reject)));
        if let Err(t) = self.react(e, (Some(s), 0), Step::Cancel, outcome, settles) {
            e.release(d.promise);
            return Err(t);
        }
        Ok(d.promise)
    }
}
