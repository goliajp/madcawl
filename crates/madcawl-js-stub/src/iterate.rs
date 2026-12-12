//! Iterating an array: the stub's arrays carry no `Symbol.iterator`, so
//! an object with an own numeric `length` (what `new_array` makes) has
//! as its @@iterator method a function giving an iterator over its
//! indices, as `Array.prototype.values` does.

use madcawl_js::{Builtins as _, Engine as _, Host, Key, Owned};
use madcawl_str::{DomString, atom};

use crate::cell::{Body, Cell, PropKey};
use crate::isolate::{Realm, Stub};
use crate::value::{UNDEFINED, Value};

impl Stub {
    pub(crate) fn array_iterator_method<H: Host<Stub>>(&mut self, realm: Realm, v: Value) -> Owned<Value> {
        if !v.is_cell() {
            return Stub::owned(UNDEFINED);
        }
        // SAFETY: a live cell, read only
        let c = unsafe { Cell::at(v) };
        let length = PropKey::Name(atom!("length"));
        let array = matches!(c.body, Body::Object) && c.props.iter().any(|&(k, x)| k == length && x.as_number().is_some());
        if !array {
            return Stub::owned(UNDEFINED);
        }
        self.new_closure::<H>(realm, values::<H>, Vec::new())
    }
}

fn realm(e: &Stub) -> Realm {
    e.current_realm().expect("called in a realm")
}

/// `values()` on `this`: an iterator whose `next` reads `this` index by index.
fn values<H: Host<Stub>>(e: &mut Stub, h: &mut H, _: &[Value], this: Value, _: &[Value]) -> Owned<Value> {
    let r = realm(e);
    let at = e.new_object(r);
    let it = e.new_object(r);
    let arr = e.retain(this);
    let next = e.new_closure::<H>(r, next::<H>, vec![arr, at]);
    e.set(h, it.get(), Key::Str(&DomString::from_wtf8(b"next")), next.get());
    e.release(next);
    it
}

fn next<H: Host<Stub>>(e: &mut Stub, h: &mut H, caps: &[Value], _: Value, _: &[Value]) -> Owned<Value> {
    let (arr, at) = (caps[0], caps[1]);
    let number = |e: &mut Stub, h: &mut H, obj: Value, k: Key<'_>| {
        let v = e.get(h, obj, k);
        let n = e.as_number(v.get()).unwrap_or(0.0);
        e.release(v);
        n
    };
    let i = number(e, h, at, Key::Str(&DomString::from_wtf8(b"index")));
    let len = number(e, h, arr, Key::Name(atom!("length")));
    let out = e.new_object(realm(e));
    let done = i >= len;
    if !done {
        let v = e.get(h, arr, Key::Index(i as u32));
        e.set(h, out.get(), Key::Str(&DomString::from_wtf8(b"value")), v.get());
        e.release(v);
        e.set(h, at, Key::Str(&DomString::from_wtf8(b"index")), Stub::number(i + 1.0));
    }
    e.set(h, out.get(), Key::Str(&DomString::from_wtf8(b"done")), Stub::boolean(done));
    out
}
