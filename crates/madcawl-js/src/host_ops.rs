//! The collector's and the wrapper protocol's callbacks of a host class.

use crate::engine::Engine;
use crate::value::HostRef;

/// What the collector and the wrapper protocol ask of a host object.
///
/// `traverse` reports every counted edge out of `obj` exactly once:
/// one reported too few leaks a cycle, one too many frees a live
/// object. It runs on the isolate's thread inside a collection and must
/// not run script, allocate engine objects, make wrappers, change a
/// count or change an edge. `unlink` gives up the edges of an object
/// found to be garbage; the object stays usable until the batch ends,
/// since others in its cycle may still read it. It runs no script and
/// makes no wrapper (it gets no engine to do either with). `can_skip` says the
/// object is certainly alive (a node in an active document), so the
/// collector does not enter it.
pub struct HostOps<E: Engine, H: 'static> {
    pub traverse: fn(&H, HostRef, &mut <E as Engine>::Tracer),
    pub unlink: fn(&mut H, HostRef, &mut <E as Engine>::Unlinker),
    pub can_skip: fn(&H, HostRef) -> bool,
    /// The wrapper of `obj` gained state script could observe (an own
    /// property, use as a weak key or target, a changed prototype, a
    /// frozen or sealed object). The engine has added one count to the
    /// wrapper for the edge from `obj`; the host marks the edge as
    /// strong and reports it from then on.
    pub wrapper_needs_preserve: fn(&mut H, HostRef),
    /// The wrapper of `obj` is gone: the host clears its wrapper word and
    /// gives up the count the wrapper held on `obj`.
    pub wrapper_died: fn(&mut H, HostRef),
}
