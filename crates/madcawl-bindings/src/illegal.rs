//! The TypeError a member throws when it is called with a `this` that
//! is not an object of its interface: it names the member and what the
//! `this` was. Only the throw builds text; the brand check that passes
//! allocates nothing.

use madcawl_js::{Engine, ErrorKind, Host, ValueKind};

use crate::convert::{Thrown, throw};
use crate::host::DomHost;

/// Throw "illegal invocation: `member` called on …"; `member` is the
/// interface and member the glue was made for, as `Node.appendChild`.
#[cold]
pub(crate) fn illegal<E: Engine>(e: &mut E, h: &DomHost<E>, this: E::Value, member: &'static str) -> Thrown {
    let on = what(e, h, this);
    throw(e, ErrorKind::Type, &format!("illegal invocation: {member} called on {on}"))
}

/// What `this` is: the class of a wrapper, Window for the global
/// object, or the kind of any other value. Reads no property, so it
/// runs no page code.
fn what<E: Engine>(e: &mut E, h: &DomHost<E>, this: E::Value) -> &'static str {
    let kind = e.kind(this);
    match kind {
        ValueKind::Undefined => return "undefined",
        ValueKind::Null => return "null",
        ValueKind::Boolean => return "a boolean",
        ValueKind::Number => return "a number",
        ValueKind::String => return "a string",
        ValueKind::Symbol => return "a symbol",
        ValueKind::Object | ValueKind::Function => {}
    }
    let global = e.global(h.realm);
    let is_global = E::to_bits(global.get()) == E::to_bits(this);
    e.release(global);
    if is_global {
        return "Window";
    }
    for &class in DomHost::<E>::INTERFACES {
        if let Some(obj) = e.host_of(this, class) {
            return h.class_of(obj).name;
        }
    }
    if kind == ValueKind::Function { "Function" } else { "Object" }
}
