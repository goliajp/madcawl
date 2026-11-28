//! What the objects of the Streams Standard hold that is script's: each
//! stream, controller, reader and writer keeps its script values (the
//! underlying source or sink and its methods, the size function, the
//! queued chunks, its promises and their resolving functions, and the
//! wrappers of the objects it is tied to) as members of its own wrapper,
//! so the engine's collector sees every edge, and a stream whose objects
//! script no longer reaches goes with them. Each of these side objects
//! gets its wrapper when it is made. The promises the algorithms wait
//! on are reacted to in `stream_react.rs`.

use std::collections::{HashMap, VecDeque};

use madcawl_js::{Engine, ErrorKind, Member, Owned};

use crate::convert::{Thrown, plain};
use crate::host::DomHost;
use crate::side::SideRef;

/// The most chunks one queue holds; enqueueing past it errors the stream.
pub(crate) const MAX_QUEUE: usize = 1 << 16;

/// A queued chunk and its size; a writable stream's close sentinel has
/// no value.
pub(crate) struct Entry<E: Engine> {
    pub value: Member<E>,
    pub size: f64,
    pub close: bool,
}

/// A pending read or write: its promise's resolving functions, or the
/// pipe it reads for.
pub(crate) struct Request<E: Engine> {
    pub pipe: Option<u64>,
    pub resolve: Member<E>,
    pub reject: Member<E>,
}

pub(crate) struct Values<E: Engine> {
    /// Where its promises and objects are made.
    pub realm: E::Realm,
    /// Fixed members, by the indexes each kind names.
    slots: Box<[Member<E>]>,
    pub queue: VecDeque<Entry<E>>,
    pub requests: VecDeque<Request<E>>,
}

/// What a call into script came to: its result, or what it threw.
pub(crate) type Outcome<E> = Result<Owned<<E as Engine>::Value>, Owned<<E as Engine>::Value>>;

pub(crate) struct Streams<E: Engine> {
    pub values: HashMap<SideRef, Box<Values<E>>>,
    pub(crate) reactions: HashMap<u64, crate::stream_react::Reaction<E>>,
    pub pipes: HashMap<u64, crate::pipe::Pipe<E>>,
    /// The last reaction or pipe id given; 0 is never one.
    next: u64,
}

impl<E: Engine> Streams<E> {
    pub(crate) fn new() -> Self {
        Streams { values: HashMap::new(), reactions: HashMap::new(), pipes: HashMap::new(), next: 0 }
    }

    pub(crate) fn take_id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// The members of `r` for the collector.
    pub(crate) fn trace(&self, r: SideRef, t: &mut E::Tracer) {
        let Some(v) = self.values.get(&r) else { return };
        let requests = v.requests.iter().flat_map(|q| [&q.resolve, &q.reject]);
        for m in v.slots.iter().chain(v.queue.iter().map(|q| &q.value)).chain(requests) {
            m.trace(t);
        }
    }

    pub(crate) fn unlink(&mut self, r: SideRef, u: &mut E::Unlinker) {
        for mut m in self.values.get_mut(&r).map(|v| v.take_members()).into_iter().flatten() {
            m.unlink(u);
        }
    }

    /// `r` is freed: what it held goes.
    pub(crate) fn free(&mut self, e: &mut E, r: SideRef) {
        for mut m in self.values.remove(&r).into_iter().flat_map(|v| (*v).members()) {
            m.clear(e);
        }
    }

    /// `r`'s wrapper died, and its members with it; `r` keeps its room
    /// for members, empty, while it lives.
    pub(crate) fn forget(&mut self, r: SideRef) {
        for mut m in self.values.get_mut(&r).map(|v| v.take_members()).into_iter().flatten() {
            m.forget();
        }
    }
}

impl<E: Engine> Values<E> {
    /// Every member taken out, the slots left empty.
    fn take_members(&mut self) -> Vec<Member<E>> {
        let mut out: Vec<Member<E>> = self.slots.iter_mut().map(|m| std::mem::replace(m, Member::empty())).collect();
        out.extend(self.queue.drain(..).map(|q| q.value));
        out.extend(self.requests.drain(..).flat_map(|q| [q.resolve, q.reject]));
        out
    }

    pub(crate) fn members(self) -> impl Iterator<Item = Member<E>> {
        let Values { slots, queue, requests, .. } = self;
        let requests = requests.into_iter().flat_map(|q| [q.resolve, q.reject]);
        slots.into_vec().into_iter().chain(queue.into_iter().map(|q| q.value)).chain(requests)
    }
}

impl<E: Engine> DomHost<E> {
    /// A new side object of `data` with its wrapper, and room for its
    /// members, whose promises and functions `realm` makes; the wrapper,
    /// with a count. The wrapper is made in the host's realm, as every
    /// side object's is, so it does not go with a child window's realm
    /// (a constructor gives it the prototype `new.target` names).
    pub(crate) fn new_stream_object(&mut self, e: &mut E, realm: E::Realm, data: crate::side::SideData, slots: usize) -> (SideRef, Owned<E::Value>) {
        let r = self.sides.add(data);
        let w = self.wrap_side(e, r);
        let values = Values { realm, slots: (0..slots).map(|_| Member::empty()).collect(), queue: VecDeque::new(), requests: VecDeque::new() };
        self.streams.values.insert(r, Box::new(values));
        (r, w)
    }

    pub(crate) fn sv(&self, r: SideRef) -> &Values<E> {
        self.streams.values.get(&r).expect("a stream object's members")
    }

    pub(crate) fn sv_mut(&mut self, r: SideRef) -> &mut Values<E> {
        self.streams.values.get_mut(&r).expect("a stream object's members")
    }

    pub(crate) fn stream_realm(&self, r: SideRef) -> E::Realm {
        self.sv(r).realm
    }

    /// `v` as a member of `r`'s wrapper; empty once that wrapper is gone.
    pub(crate) fn stream_member(&mut self, e: &mut E, r: SideRef, v: E::Value) -> Member<E> {
        match self.live_side_wrapper(e, r) {
            Some(w) => {
                let m = Member::of(e, w.get(), v);
                e.release(w);
                m
            }
            None => Member::empty(),
        }
    }

    /// Slot `i` of `r`; undefined when empty.
    pub(crate) fn slot(&self, r: SideRef, i: usize) -> E::Value {
        self.sv(r).slots[i].get().unwrap_or_else(E::undefined)
    }

    pub(crate) fn has_slot(&self, r: SideRef, i: usize) -> bool {
        self.sv(r).slots[i].get().is_some()
    }

    pub(crate) fn put_slot(&mut self, e: &mut E, r: SideRef, i: usize, v: E::Value) {
        let m = self.stream_member(e, r, v);
        let mut old = std::mem::replace(&mut self.sv_mut(r).slots[i], m);
        old.clear(e);
    }

    /// Put `m`, a member of `r`'s wrapper already, in slot `i`.
    pub(crate) fn move_to_slot(&mut self, e: &mut E, r: SideRef, i: usize, m: Member<E>) {
        let mut old = std::mem::replace(&mut self.sv_mut(r).slots[i], m);
        old.clear(e);
    }

    pub(crate) fn clear_slot(&mut self, e: &mut E, r: SideRef, i: usize) {
        let mut old = std::mem::replace(&mut self.sv_mut(r).slots[i], Member::empty());
        old.clear(e);
    }

    /// Slot `i` taken out, with a count of its own; undefined when empty.
    pub(crate) fn take_slot(&mut self, e: &mut E, r: SideRef, i: usize) -> Owned<E::Value> {
        let v = self.slot(r, i);
        let out = if v == E::undefined() { plain::<E>(v) } else { e.retain(v) };
        self.clear_slot(e, r, i);
        out
    }

    /// A new pending promise of `r`'s realm in slot `p`, its resolving
    /// functions in `p + 1` and `p + 2`.
    pub(crate) fn pending_promise(&mut self, e: &mut E, r: SideRef, p: usize) -> Result<(), Thrown> {
        let d = e.new_promise(self.stream_realm(r)).ok_or(Thrown)?;
        for (i, v) in [d.promise, d.resolve, d.reject].into_iter().enumerate() {
            self.put_slot(e, r, p + i, v.get());
            e.release(v);
        }
        Ok(())
    }

    /// Whether the promise in slot `p` of `r` is still pending.
    pub(crate) fn is_pending(&self, r: SideRef, p: usize) -> bool {
        self.has_slot(r, p + 1)
    }

    /// Settle the promise in slot `p` of `r`, if pending: fulfil it with
    /// `v`, or reject it with `v` when `!ok`.
    pub(crate) fn settle_slot(&mut self, e: &mut E, r: SideRef, p: usize, ok: bool, v: E::Value) {
        if !self.is_pending(r, p) {
            return;
        }
        let f = self.take_slot(e, r, if ok { p + 1 } else { p + 2 });
        self.clear_slot(e, r, if ok { p + 2 } else { p + 1 });
        let out = e.call(self, f.get(), E::undefined(), &[v]);
        e.release(f);
        self.drop_result(e, out);
    }

    /// A new promise in slot `p` of `r`, already rejected with `v` and
    /// marked handled.
    pub(crate) fn rejected_slot(&mut self, e: &mut E, r: SideRef, p: usize, v: E::Value) -> Result<(), Thrown> {
        self.pending_promise(e, r, p)?;
        self.settle_slot(e, r, p, false, v);
        let promise = self.slot(r, p);
        self.mark_handled(e, self.stream_realm(r), promise);
        Ok(())
    }

    /// A promise of `realm` fulfilled with `v`, or rejected when `!ok`.
    pub(crate) fn settled_promise(&mut self, e: &mut E, realm: E::Realm, ok: bool, v: E::Value) -> Result<Owned<E::Value>, Thrown> {
        let d = e.new_promise(realm).ok_or(Thrown)?;
        let out = e.call(self, if ok { d.resolve.get() } else { d.reject.get() }, E::undefined(), &[v]);
        self.drop_result(e, out);
        e.release(d.resolve);
        e.release(d.reject);
        Ok(d.promise)
    }

    /// The result of calling a resolving function, which never throws.
    pub(crate) fn drop_result(&mut self, e: &mut E, out: Owned<E::Value>) {
        if E::is_thrown(out.get()) {
            let _sentinel = out.into_raw();
            if let Some(x) = e.take_exception() {
                e.release(x);
            }
        } else {
            e.release(out);
        }
    }

    /// An error value of `kind` with `message`, not thrown.
    pub(crate) fn error_value(&mut self, e: &mut E, kind: ErrorKind, message: &str) -> Owned<E::Value> {
        let _sentinel = e.throw_error(kind, message).into_raw();
        e.take_exception().unwrap_or_else(|| plain::<E>(E::undefined()))
    }

    /// Call `f` on `this`: its result, or what it threw; `Err` when script
    /// is halted.
    pub(crate) fn call_script(&mut self, e: &mut E, f: E::Value, this: E::Value, args: &[E::Value]) -> Result<Outcome<E>, Thrown> {
        let out = e.call(self, f, this, args);
        if !E::is_thrown(out.get()) {
            return Ok(Ok(out));
        }
        let _sentinel = out.into_raw();
        e.take_exception().map(Err).ok_or(Thrown)
    }
}
