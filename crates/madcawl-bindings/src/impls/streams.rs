//! ReadableStream, its default reader and its default controller, called
//! by the generated glue (`readable.rs`, `readable_reader.rs`,
//! `pipe.rs`).

use madcawl_js::{Engine, ErrorKind, Owned};

use crate::convert::{Any, Thrown, throw};
use crate::dict::{convert, dictionary, member};
use crate::host::DomHost;
use crate::side::SideRef;

/// The stream `v` is a wrapper of, if it is a ReadableStream.
fn readable_of<E: Engine>(e: &E, h: &DomHost<E>, v: E::Value) -> Option<SideRef> {
    e.host_of(v, &crate::generated::ReadableStreamClass::<E>::DEF).and_then(|o| h.sides.of(o))
}

/// The stream `v` is a wrapper of, if it is a WritableStream.
pub(crate) fn writable_of<E: Engine>(e: &E, h: &DomHost<E>, v: E::Value) -> Option<SideRef> {
    e.host_of(v, &crate::generated::WritableStreamClass::<E>::DEF).and_then(|o| h.sides.of(o))
}

/// A promise of the caller's realm rejected with what the steps threw:
/// a promise-returning member reports its errors that way.
pub(crate) fn rejecting<E: Engine>(e: &mut E, h: &mut DomHost<E>, r: Result<Owned<E::Value>, Thrown>) -> Result<Any<E>, Thrown> {
    let x = match r {
        Ok(p) => return Ok(Any(p)),
        Err(Thrown) => e.take_exception().ok_or(Thrown)?,
    };
    let realm = h.caller_realm(e)?;
    let p = h.settled_promise(e, realm, false, x.get());
    e.release(x);
    p.map(Any)
}

pub(crate) mod readable_stream {
    use super::*;

    pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, source: E::Value, strategy: E::Value) -> Result<SideRef, Thrown> {
        let realm = h.caller_realm(e)?;
        h.readable_new(e, realm, source, strategy)
    }

    pub(crate) fn locked<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
        Ok(h.rs(this).reader.is_some())
    }

    pub(crate) fn cancel<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, reason: E::Value) -> Result<Any<E>, Thrown> {
        let r = if h.rs(this).reader.is_some() { Err(throw(e, ErrorKind::Type, "the stream is locked to a reader")) } else { h.readable_cancel(e, this, reason) };
        rejecting(e, h, r)
    }

    pub(crate) fn get_reader<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, options: E::Value) -> Result<SideRef, Thrown> {
        if let Some(d) = dictionary(e, options, "the reader options")? {
            let mode = convert(e, h, d, "mode", |e, h, v| e.to_string(h, v).ok_or(Thrown))?;
            match mode {
                None => {}
                Some(m) if m.eq_str("byob") => return Err(throw(e, ErrorKind::Type, "the stream is not a byte stream")),
                Some(_) => return Err(throw(e, ErrorKind::Type, "the reader mode is not \"byob\"")),
            }
        }
        let realm = h.caller_realm(e)?;
        h.acquire_reader(e, realm, this)
    }

    /// The pipe options: preventClose, preventAbort and preventCancel. A
    /// signal must be an AbortSignal; it is not acted on yet.
    fn pipe_options<E: Engine>(e: &mut E, h: &mut DomHost<E>, options: E::Value) -> Result<(bool, bool, bool), Thrown> {
        let Some(d) = dictionary(e, options, "the pipe options")? else { return Ok((false, false, false)) };
        let flag = |e: &mut E, h: &mut DomHost<E>, name| convert(e, h, d, name, |e, _, v| Ok(e.to_boolean(v))).map(|b| b.unwrap_or(false));
        let abort = flag(e, h, "preventAbort")?;
        let cancel = flag(e, h, "preventCancel")?;
        let close = flag(e, h, "preventClose")?;
        if let Some(s) = member(e, h, d, "signal")? {
            let ok = e.host_of(s.get(), &crate::generated::AbortSignalClass::<E>::DEF).is_some();
            e.release(s);
            if !ok {
                return Err(throw(e, ErrorKind::Type, "the pipe's signal is not an AbortSignal"));
            }
        }
        Ok((close, abort, cancel))
    }

    fn start_pipe<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, dest: E::Value, options: E::Value) -> Result<Owned<E::Value>, Thrown> {
        let Some(dest) = writable_of(e, h, dest) else { return Err(throw(e, ErrorKind::Type, "the destination is not a WritableStream")) };
        let prevent = pipe_options(e, h, options)?;
        if h.rs(this).reader.is_some() {
            return Err(throw(e, ErrorKind::Type, "the stream is locked to a reader"));
        }
        if h.ws(dest).writer.is_some() {
            return Err(throw(e, ErrorKind::Type, "the destination is locked to a writer"));
        }
        let realm = h.caller_realm(e)?;
        h.pipe_to(e, realm, this, dest, prevent)
    }

    pub(crate) fn pipe_to<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, dest: E::Value, options: E::Value) -> Result<Any<E>, Thrown> {
        let r = start_pipe(e, h, this, dest, options);
        rejecting(e, h, r)
    }

    pub(crate) fn pipe_through<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, transform: E::Value, options: E::Value) -> Result<SideRef, Thrown> {
        let Some(d) = dictionary(e, transform, "the transform")? else { return Err(throw(e, ErrorKind::Type, "the transform is not a dictionary")) };
        let readable = member(e, h, d, "readable")?;
        let readable = readable.map(|v| {
            let r = readable_of(e, h, v.get());
            e.release(v);
            r
        });
        let Some(Some(readable)) = readable else { return Err(throw(e, ErrorKind::Type, "the transform's readable is not a ReadableStream")) };
        let writable = member(e, h, d, "writable")?;
        let Some(w) = writable else { return Err(throw(e, ErrorKind::Type, "the transform's writable is not a WritableStream")) };
        let r = (|| {
            let Some(dest) = writable_of(e, h, w.get()) else { return Err(throw(e, ErrorKind::Type, "the transform's writable is not a WritableStream")) };
            let prevent = pipe_options(e, h, options)?;
            if h.rs(this).reader.is_some() {
                return Err(throw(e, ErrorKind::Type, "the stream is locked to a reader"));
            }
            if h.ws(dest).writer.is_some() {
                return Err(throw(e, ErrorKind::Type, "the transform's writable is locked to a writer"));
            }
            let realm = h.caller_realm(e)?;
            let p = h.pipe_to(e, realm, this, dest, prevent)?;
            h.mark_handled(e, realm, p.get());
            e.release(p);
            Ok(readable)
        })();
        e.release(w);
        r
    }
}

pub(crate) mod readable_stream_default_reader {
    use super::*;

    pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, stream: E::Value) -> Result<SideRef, Thrown> {
        let Some(s) = readable_of(e, h, stream) else { return Err(throw(e, ErrorKind::Type, "not a ReadableStream")) };
        let realm = h.caller_realm(e)?;
        h.acquire_reader(e, realm, s)
    }

    pub(crate) fn closed<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
        Ok(Any(h.reader_closed(e, this)))
    }

    pub(crate) fn read<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
        let r = h.reader_read_promise(e, this);
        rejecting(e, h, r)
    }

    pub(crate) fn release_lock<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<(), Thrown> {
        h.reader_release(e, this)
    }

    pub(crate) fn cancel<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, reason: E::Value) -> Result<Any<E>, Thrown> {
        let r = h.reader_cancel(e, this, reason);
        rejecting(e, h, r)
    }
}

pub(crate) mod readable_stream_default_controller {
    use super::*;

    pub(crate) fn desired_size<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
        let s = h.controlled_stream(this);
        Ok(Any(crate::convert::plain::<E>(h.desired_size(s).map_or_else(E::null, E::number))))
    }

    pub(crate) fn close<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<(), Thrown> {
        let s = h.controlled_stream(this);
        h.controller_close(e, s)
    }

    pub(crate) fn enqueue<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, chunk: E::Value) -> Result<(), Thrown> {
        let s = h.controlled_stream(this);
        h.controller_enqueue(e, s, chunk)
    }

    pub(crate) fn error<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, v: E::Value) -> Result<(), Thrown> {
        let s = h.controlled_stream(this);
        h.controller_error(e, s, v);
        Ok(())
    }
}
