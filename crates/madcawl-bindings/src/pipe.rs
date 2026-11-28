//! ReadableStreamPipeTo: a reader of the source and a writer of the
//! destination, moved on by a microtask whenever either stream changes.
//! A chunk read is written at once; reading waits while the destination
//! has backpressure. Errors and closes travel as the standard has them,
//! and a shutdown waits for the writes already made before it acts and
//! releases both. The `signal` option is not acted on yet. A pipe holds
//! both streams until it finishes; at most `MAX_PENDING` are under way.

use madcawl_js::{Bound, Ctx, Engine, ErrorKind, HostFn, Owned, Root};

use crate::convert::{Thrown, run};
use crate::host::DomHost;
use crate::readable::State;
use crate::readable_reader::ReadEnd;
use crate::side::SideRef;
use crate::stream_react::Step;
use crate::writable::WState;

#[derive(Clone, Copy)]
enum Action {
    Nothing,
    AbortDest,
    CancelSource,
    CloseDest,
}

pub(crate) struct Pipe<E: Engine> {
    pub realm: E::Realm,
    source: SideRef,
    dest: SideRef,
    reader: SideRef,
    writer: SideRef,
    /// The wrappers of the four, and the step function.
    keep: Vec<Root<E>>,
    job: Root<E>,
    promise: (Root<E>, Root<E>),
    prevent: (bool, bool, bool),
    reading: bool,
    scheduled: bool,
    /// The shutdown under way: its action, and the error it ends with.
    shutdown: Option<(Action, Option<Root<E>>)>,
    acting: bool,
}

impl<E: Engine> Pipe<E> {
    pub(crate) fn release(self, e: &mut E) {
        let Pipe { keep, job, promise, shutdown, .. } = self;
        for r in keep.into_iter().chain([job, promise.0, promise.1]).chain(shutdown.and_then(|s| s.1)) {
            r.release(e);
        }
    }
}

impl<E: Engine> DomHost<E> {
    /// ReadableStreamPipeTo from `s` into `dest`, neither locked: a
    /// promise of `realm`; `prevent` is preventClose, preventAbort and
    /// preventCancel.
    pub(crate) fn pipe_to(&mut self, e: &mut E, realm: E::Realm, s: SideRef, dest: SideRef, prevent: (bool, bool, bool)) -> Result<Owned<E::Value>, Thrown> {
        if self.streams.pipes.len() >= crate::stream_react::MAX_PENDING {
            return Err(crate::convert::throw(e, ErrorKind::Range, "too many pipes are under way at once"));
        }
        let reader = self.acquire_reader(e, realm, s)?;
        let writer = match self.acquire_writer(e, realm, dest) {
            Ok(w) => w,
            Err(t) => {
                self.reader_release(e, reader)?;
                return Err(t);
            }
        };
        self.rs_mut(s).disturbed = true;
        let d = e.new_promise(realm).ok_or(Thrown)?;
        let id = self.streams.take_id();
        // SAFETY: the step reads its context as E and DomHost<E>
        let bound = unsafe { Bound::<HostFn, E, DomHost<E>>::host_fn(step_abi::<E>) };
        let job = Root::new(e.new_function(realm, "", 0, bound, id));
        let keep = [s, dest, reader, writer].into_iter().filter_map(|r| self.live_side_wrapper(e, r)).map(Root::new).collect();
        let pipe = Pipe {
            realm, source: s, dest, reader, writer, keep, job, promise: (Root::new(d.resolve), Root::new(d.reject)), prevent,
            reading: false, scheduled: false, shutdown: None, acting: false,
        };
        self.streams.pipes.insert(id, pipe);
        self.rs_mut(s).pipe = Some(id);
        self.ws_mut(dest).pipe = Some(id);
        self.notify_pipe(e, Some(id));
        Ok(d.promise)
    }

    /// Have pipe `id` look at its streams again, in a microtask.
    pub(crate) fn notify_pipe(&mut self, e: &mut E, id: Option<u64>) {
        let Some(p) = id.and_then(|id| self.streams.pipes.get_mut(&id)) else { return };
        if std::mem::replace(&mut p.scheduled, true) {
            return;
        }
        let job = e.retain(p.job.get());
        let realm = p.realm;
        e.enqueue_microtask(realm, job, crate::convert::plain::<E>(E::undefined()));
    }

    /// A read pipe `id` made ended.
    pub(crate) fn pipe_read_done(&mut self, e: &mut E, id: u64, end: ReadEnd<E::Value>) {
        let Some(p) = self.streams.pipes.get_mut(&id) else { return };
        p.reading = false;
        let writer = p.writer;
        if let ReadEnd::Chunk(v) = end
            && let Ok(w) = self.writer_write(e, writer, v)
        {
            let realm = self.stream_realm(writer);
            self.mark_handled(e, realm, w.get());
            e.release(w);
        }
        self.notify_pipe(e, Some(id));
    }

    fn pipe_step(&mut self, e: &mut E, id: u64) -> Result<(), Thrown> {
        let Some(p) = self.streams.pipes.get_mut(&id) else { return Ok(()) };
        p.scheduled = false;
        let (source, dest, reader, prevent) = (p.source, p.dest, p.reader, p.prevent);
        if p.shutdown.is_none() {
            let (rstate, wstate) = (self.rs(source).state, self.ws(dest).state);
            let (close, abort, cancel) = prevent;
            let start = if rstate == State::Errored {
                let err = e.retain(self.slot(source, crate::readable::ERROR));
                Some((if abort { Action::Nothing } else { Action::AbortDest }, Some(err)))
            } else if wstate == WState::Errored {
                let err = e.retain(self.slot(dest, crate::writable::ERROR));
                Some((if cancel { Action::Nothing } else { Action::CancelSource }, Some(err)))
            } else if rstate == State::Closed {
                Some((if close { Action::Nothing } else { Action::CloseDest }, None))
            } else if self.close_queued_or_in_flight(dest) || wstate == WState::Closed {
                let err = self.error_value(e, ErrorKind::Type, "the destination is closing or closed");
                Some((if cancel { Action::Nothing } else { Action::CancelSource }, Some(err)))
            } else {
                None
            };
            let p = self.streams.pipes.get_mut(&id).expect("the pipe stepped");
            match start {
                Some((a, err)) => p.shutdown = Some((a, err.map(Root::new))),
                None => {
                    if !p.reading && !self.ws(dest).backpressure && wstate == WState::Writable {
                        self.streams.pipes.get_mut(&id).expect("the pipe stepped").reading = true;
                        self.reader_read(e, reader, Some(id), None)?;
                    }
                    return Ok(());
                }
            }
        }
        let p = &self.streams.pipes[&id];
        if p.acting || (self.ws(dest).state == WState::Writable && !self.close_queued_or_in_flight(dest) && self.writes_pending(dest)) {
            return Ok(());
        }
        let p = self.streams.pipes.get_mut(&id).expect("the pipe stepped");
        p.acting = true;
        let (action, err) = p.shutdown.as_ref().map(|(a, r)| (*a, r.as_ref().map_or(E::undefined(), Root::get))).expect("a shutdown");
        let writer = p.writer;
        let promise = match action {
            Action::Nothing => return self.pipe_finish(e, id, None),
            Action::AbortDest => self.writable_abort(e, dest, err),
            Action::CancelSource => self.readable_cancel(e, source, err),
            Action::CloseDest => self.writer_close_propagating(e, writer),
        }?;
        self.react(e, (None, id), Step::PipeAction, Ok(promise), None)
    }

    /// A shutdown's action settled.
    pub(crate) fn pipe_action_done(&mut self, e: &mut E, id: u64, ok: bool, v: E::Value) -> Result<(), Thrown> {
        self.pipe_finish(e, id, (!ok).then_some(v))
    }

    /// Finalize: release the writer and the reader, and settle the pipe's
    /// promise with the shutdown's error, or `error` when one is given.
    fn pipe_finish(&mut self, e: &mut E, id: u64, error: Option<E::Value>) -> Result<(), Thrown> {
        let Some(p) = self.streams.pipes.remove(&id) else { return Ok(()) };
        self.rs_mut(p.source).pipe = None;
        self.ws_mut(p.dest).pipe = None;
        let r = self.writer_release(e, p.writer).and_then(|()| self.reader_release(e, p.reader));
        let shutdown_error = p.shutdown.as_ref().and_then(|(_, r)| r.as_ref().map(Root::get));
        let (f, v) = match error.or(shutdown_error) {
            Some(x) => (p.promise.1.get(), x),
            None => (p.promise.0.get(), E::undefined()),
        };
        let out = e.call(self, f, E::undefined(), &[v]);
        self.drop_result(e, out);
        p.release(e);
        r
    }
}

fn step<E: Engine>(e: &mut E, h: &mut DomHost<E>, id: u64, _: E::Value, _: &[E::Value]) -> Owned<E::Value> {
    run(e, h, |e, h| h.pipe_step(e, id))
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn step_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, step::<E>) }
}
