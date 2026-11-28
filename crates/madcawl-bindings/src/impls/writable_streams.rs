//! WritableStream, its default writer and its default controller, called
//! by the generated glue (`writable.rs`, `writable_writer.rs`).

use madcawl_js::{Engine, ErrorKind};

use super::streams::{rejecting, writable_of};
use crate::convert::{Any, Thrown, plain, throw};
use crate::host::DomHost;
use crate::side::SideRef;

pub(crate) mod writable_stream {
    use super::*;

    pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, sink: E::Value, strategy: E::Value) -> Result<SideRef, Thrown> {
        let realm = h.caller_realm(e)?;
        h.writable_new(e, realm, sink, strategy)
    }

    pub(crate) fn locked<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
        Ok(h.ws(this).writer.is_some())
    }

    pub(crate) fn abort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, reason: E::Value) -> Result<Any<E>, Thrown> {
        let r = if h.ws(this).writer.is_some() { Err(throw(e, ErrorKind::Type, "the stream is locked to a writer")) } else { h.writable_abort(e, this, reason) };
        rejecting(e, h, r)
    }

    pub(crate) fn close<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
        let r = if h.ws(this).writer.is_some() {
            Err(throw(e, ErrorKind::Type, "the stream is locked to a writer"))
        } else if h.close_queued_or_in_flight(this) {
            Err(throw(e, ErrorKind::Type, "the stream is closing"))
        } else {
            h.writable_close(e, this)
        };
        rejecting(e, h, r)
    }

    pub(crate) fn get_writer<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
        let realm = h.caller_realm(e)?;
        h.acquire_writer(e, realm, this)
    }
}

pub(crate) mod writable_stream_default_writer {
    use super::*;

    pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, stream: E::Value) -> Result<SideRef, Thrown> {
        let Some(s) = writable_of(e, h, stream) else { return Err(throw(e, ErrorKind::Type, "not a WritableStream")) };
        let realm = h.caller_realm(e)?;
        h.acquire_writer(e, realm, s)
    }

    pub(crate) fn closed<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
        Ok(Any(h.writer_promise(e, this, true)))
    }

    pub(crate) fn ready<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
        Ok(Any(h.writer_promise(e, this, false)))
    }

    pub(crate) fn desired_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
        let n = h.writer_desired_size(e, this)?;
        Ok(Any(plain::<E>(n.map_or_else(E::null, E::number))))
    }

    pub(crate) fn abort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, reason: E::Value) -> Result<Any<E>, Thrown> {
        let r = h.writer_abort(e, this, reason);
        rejecting(e, h, r)
    }

    pub(crate) fn close<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
        let r = h.writer_close(e, this);
        rejecting(e, h, r)
    }

    pub(crate) fn release_lock<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<(), Thrown> {
        h.writer_release(e, this)
    }

    pub(crate) fn write<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, chunk: E::Value) -> Result<Any<E>, Thrown> {
        let r = h.writer_write(e, this, chunk);
        rejecting(e, h, r)
    }
}

pub(crate) mod writable_stream_default_controller {
    use super::*;

    pub(crate) fn error<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, v: E::Value) -> Result<(), Thrown> {
        let s = h.sink_stream(this);
        h.writable_controller_error(e, s, v)
    }
}
