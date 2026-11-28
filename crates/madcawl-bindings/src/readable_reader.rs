//! ReadableStreamDefaultReader and what a stream does to its reader as
//! it closes or errors. A read is a promise's resolving functions, or
//! the pipe it reads for (`pipe.rs`), kept on the reader.

use madcawl_js::{Engine, ErrorKind, Key, Owned};
use madcawl_str::DomString;

use crate::convert::{Thrown, throw};
use crate::host::DomHost;
use crate::readable::{ERROR, READER, State};
use crate::side::{SideData, SideRef};
use crate::streams::Request;

/// A reader's members: its stream's wrapper while it has one, and its
/// closed promise with that promise's resolving functions.
const STREAM: usize = 0;
const CLOSED: usize = 1;

/// How a read ends.
#[derive(Clone, Copy)]
pub(crate) enum ReadEnd<V> {
    Chunk(V),
    Close,
    Error(V),
}

impl<E: Engine> DomHost<E> {
    /// The stream of reader `r`, while it has one.
    pub(crate) fn reader_stream(&self, r: SideRef) -> Option<SideRef> {
        match &self.sides.get(r).data {
            SideData::ReadableReader(s) => *s,
            _ => unreachable!("a ReadableStreamDefaultReader's side object"),
        }
    }

    fn set_reader_stream(&mut self, r: SideRef, s: Option<SideRef>) {
        if let SideData::ReadableReader(x) = &mut self.sides.get_mut(r).data {
            *x = s;
        }
    }

    /// AcquireReadableStreamDefaultReader: a new reader of `realm` for
    /// `s`, which must not be locked.
    pub(crate) fn acquire_reader(&mut self, e: &mut E, realm: E::Realm, s: SideRef) -> Result<SideRef, Thrown> {
        if self.rs(s).reader.is_some() {
            return Err(throw(e, ErrorKind::Type, "the stream is locked to a reader"));
        }
        let (r, w) = self.new_stream_object(e, realm, SideData::ReadableReader(Some(s)), 4);
        e.release(w);
        self.rs_mut(s).reader = Some(r);
        let sw = self.live_side_wrapper(e, s);
        if let Some(sw) = sw {
            self.put_slot(e, r, STREAM, sw.get());
            e.release(sw);
        }
        let rw = self.live_side_wrapper(e, r).expect("the reader's wrapper, just made");
        self.put_slot(e, s, READER, rw.get());
        e.release(rw);
        match self.rs(s).state {
            State::Readable => self.pending_promise(e, r, CLOSED)?,
            State::Closed => {
                self.pending_promise(e, r, CLOSED)?;
                self.settle_slot(e, r, CLOSED, true, E::undefined());
            }
            State::Errored => {
                let err = self.slot(s, ERROR);
                self.rejected_slot(e, r, CLOSED, err)?;
            }
        }
        Ok(r)
    }

    pub(crate) fn reader_closed(&mut self, e: &mut E, r: SideRef) -> Owned<E::Value> {
        e.retain(self.slot(r, CLOSED))
    }

    /// ReadableStreamClose.
    pub(crate) fn readable_close(&mut self, e: &mut E, s: SideRef) {
        self.rs_mut(s).state = State::Closed;
        if let Some(r) = self.rs(s).reader {
            self.settle_slot(e, r, CLOSED, true, E::undefined());
            for q in std::mem::take(&mut self.sv_mut(r).requests) {
                self.end_read(e, r, q, ReadEnd::Close);
            }
        }
        self.notify_pipe(e, self.rs(s).pipe);
    }

    /// ReadableStreamError.
    pub(crate) fn readable_error(&mut self, e: &mut E, s: SideRef, v: E::Value) {
        self.rs_mut(s).state = State::Errored;
        self.put_slot(e, s, ERROR, v);
        if let Some(r) = self.rs(s).reader {
            self.settle_slot(e, r, CLOSED, false, v);
            let p = self.slot(r, CLOSED);
            self.mark_handled(e, self.stream_realm(r), p);
            for q in std::mem::take(&mut self.sv_mut(r).requests) {
                self.end_read(e, r, q, ReadEnd::Error(v));
            }
        }
        self.notify_pipe(e, self.rs(s).pipe);
    }

    /// ReadableStreamFulfillReadRequest: the oldest read of `s`'s reader
    /// gets `chunk`, or ends as the stream closes for `None`.
    pub(crate) fn fulfill_read(&mut self, e: &mut E, s: SideRef, chunk: Option<E::Value>) {
        let r = self.rs(s).reader.expect("a reader with a read");
        let Some(q) = self.sv_mut(r).requests.pop_front() else { return };
        self.end_read(e, r, q, chunk.map_or(ReadEnd::Close, ReadEnd::Chunk));
    }

    pub(crate) fn end_read(&mut self, e: &mut E, r: SideRef, mut q: Request<E>, end: ReadEnd<E::Value>) {
        if let Some(p) = q.pipe {
            self.pipe_read_done(e, p, end);
            return;
        }
        let out = match end {
            ReadEnd::Chunk(v) => self.iter_result(e, r, v, false).map(|o| (true, o)),
            ReadEnd::Close => self.iter_result(e, r, E::undefined(), true).map(|o| (true, o)),
            ReadEnd::Error(v) => Ok((false, e.retain(v))),
        };
        if let Ok((ok, v)) = out {
            let f = if ok { q.resolve.get() } else { q.reject.get() };
            if let Some(f) = f {
                let res = e.call(self, f, E::undefined(), &[v.get()]);
                self.drop_result(e, res);
            }
            e.release(v);
        }
        q.resolve.clear(e);
        q.reject.clear(e);
    }

    /// `{ value, done }` of `r`'s realm.
    fn iter_result(&mut self, e: &mut E, r: SideRef, v: E::Value, done: bool) -> Result<Owned<E::Value>, Thrown> {
        let o = e.new_object(self.stream_realm(r));
        let ok = e.set(self, o.get(), Key::Str(&DomString::from_latin1(b"value")), v)
            && e.set(self, o.get(), Key::Str(&DomString::from_latin1(b"done")), E::boolean(done));
        if !ok {
            e.release(o);
            if let Some(x) = e.take_exception() {
                e.release(x);
            }
            return Err(Thrown);
        }
        Ok(o)
    }

    /// ReadableStreamDefaultReaderRead with a read whose promise's
    /// resolving functions are `resolve` and `reject`, or for `pipe`.
    pub(crate) fn reader_read(&mut self, e: &mut E, r: SideRef, pipe: Option<u64>, fns: Option<(E::Value, E::Value)>) -> Result<(), Thrown> {
        let s = self.reader_stream(r).expect("a reader with a stream");
        self.rs_mut(s).disturbed = true;
        let (resolve, reject) = match fns {
            Some((a, b)) => (self.stream_member(e, r, a), self.stream_member(e, r, b)),
            None => (madcawl_js::Member::empty(), madcawl_js::Member::empty()),
        };
        let q = Request { pipe, resolve, reject };
        match self.rs(s).state {
            State::Closed => self.end_read(e, r, q, ReadEnd::Close),
            State::Errored => {
                let err = self.slot(s, ERROR);
                self.end_read(e, r, q, ReadEnd::Error(err));
            }
            State::Readable => self.pull_steps(e, s, r, q)?,
        }
        Ok(())
    }

    /// `read()`: a promise of the caller's realm.
    pub(crate) fn reader_read_promise(&mut self, e: &mut E, r: SideRef) -> Result<Owned<E::Value>, Thrown> {
        let realm = self.caller_realm(e)?;
        if self.reader_stream(r).is_none() {
            let x = self.error_value(e, ErrorKind::Type, "the reader is released");
            let p = self.settled_promise(e, realm, false, x.get());
            e.release(x);
            return p;
        }
        let d = e.new_promise(realm).ok_or(Thrown)?;
        let r2 = self.reader_read(e, r, None, Some((d.resolve.get(), d.reject.get())));
        e.release(d.resolve);
        e.release(d.reject);
        match r2 {
            Ok(()) => Ok(d.promise),
            Err(t) => {
                e.release(d.promise);
                Err(t)
            }
        }
    }

    /// ReadableStreamDefaultReaderRelease.
    pub(crate) fn reader_release(&mut self, e: &mut E, r: SideRef) -> Result<(), Thrown> {
        let Some(s) = self.reader_stream(r) else { return Ok(()) };
        let x = self.error_value(e, ErrorKind::Type, "the reader was released");
        if self.rs(s).state == State::Readable && self.is_pending(r, CLOSED) {
            self.settle_slot(e, r, CLOSED, false, x.get());
            let p = self.slot(r, CLOSED);
            self.mark_handled(e, self.stream_realm(r), p);
        } else {
            self.rejected_slot(e, r, CLOSED, x.get())?;
        }
        self.rs_mut(s).reader = None;
        self.set_reader_stream(r, None);
        self.clear_slot(e, s, READER);
        self.clear_slot(e, r, STREAM);
        for q in std::mem::take(&mut self.sv_mut(r).requests) {
            self.end_read(e, r, q, ReadEnd::Error(x.get()));
        }
        e.release(x);
        Ok(())
    }

    /// `cancel()` of reader `r`.
    pub(crate) fn reader_cancel(&mut self, e: &mut E, r: SideRef, reason: E::Value) -> Result<Owned<E::Value>, Thrown> {
        match self.reader_stream(r) {
            Some(s) => self.readable_cancel(e, s, reason),
            None => {
                let realm = self.caller_realm(e)?;
                let x = self.error_value(e, ErrorKind::Type, "the reader is released");
                let p = self.settled_promise(e, realm, false, x.get());
                e.release(x);
                p
            }
        }
    }
}

