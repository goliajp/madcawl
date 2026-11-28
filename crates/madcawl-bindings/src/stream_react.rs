//! Reacting to the promises the algorithms of the Streams Standard wait
//! on, as `await` does (`Builtins::promise_react`): a pair of host
//! functions whose data word names a reaction, which holds the wrapper
//! of the object it acts on until it runs, so a stream whose underlying
//! source never settles such a promise lives until its window closes.
//! The engine cannot tell the host when those functions are collected,
//! so the reactions waiting at once, and the pipes under way, are
//! bounded: past `MAX_PENDING` a new one is refused with a RangeError.

use madcawl_js::{Bound, Ctx, Engine, HostFn, Owned, Root};

use madcawl_js::ErrorKind;

use crate::convert::{Thrown, run, throw};
use crate::host::DomHost;
use crate::side::SideRef;
use crate::streams::Outcome;

/// The most reactions one host waits on at once, and the most pipes
/// under way.
pub(crate) const MAX_PENDING: usize = 1 << 16;

/// What a settled promise moves on.
#[derive(Clone, Copy)]
pub(crate) enum Step {
    ReadableStart,
    Pull,
    /// The cancel a script call asked for: its promise is the reaction's
    Cancel,
    WritableStart,
    Write,
    Close,
    /// A pending abort request's sink abort
    Abort,
    /// A pipe's shutdown action
    PipeAction,
}

pub(crate) struct Reaction<E: Engine> {
    /// The side object acted on, or the pipe's id.
    target: Option<SideRef>,
    pipe: u64,
    keep: Option<Root<E>>,
    step: Step,
    /// The resolving functions of the promise it settles, if any.
    settles: Option<(Root<E>, Root<E>)>,
}

impl<E: Engine> DomHost<E> {
    /// Mark `promise` handled, as a reaction that does nothing does.
    pub(crate) fn mark_handled(&mut self, e: &mut E, realm: E::Realm, promise: E::Value) {
        let f = self.reaction_function(e, realm, 0, true);
        let out = e.promise_react(self, realm, promise, f.get(), f.get());
        e.release(f);
        self.drop_result(e, out);
    }

    fn reaction_function(&mut self, e: &mut E, realm: E::Realm, id: u64, ok: bool) -> Owned<E::Value> {
        let f: HostFn = if ok { fulfilled_abi::<E> } else { rejected_abi::<E> };
        // SAFETY: both functions read their context as E and DomHost<E>
        let bound = unsafe { Bound::<HostFn, E, DomHost<E>>::host_fn(f) };
        e.new_function(realm, "", 1, bound, id)
    }

    /// Move `step` on once `outcome` (a value, or what was thrown) has
    /// settled as a promise does: a thrown one as a rejection.
    pub(crate) fn react(
        &mut self,
        e: &mut E,
        target: (Option<SideRef>, u64),
        step: Step,
        outcome: Outcome<E>,
        settles: Option<(Root<E>, Root<E>)>,
    ) -> Result<(), Thrown> {
        let realm = match target.0 {
            Some(r) => self.stream_realm(r),
            None => self.streams.pipes[&target.1].realm,
        };
        if self.streams.reactions.len() >= MAX_PENDING {
            let v = match outcome {
                Ok(v) | Err(v) => v,
            };
            e.release(v);
            if let Some((a, b)) = settles {
                a.release(e);
                b.release(e);
            }
            return Err(throw(e, ErrorKind::Range, "too many stream promises are awaited at once"));
        }
        let value = match outcome {
            Ok(v) => v,
            Err(x) => {
                let p = self.settled_promise(e, realm, false, x.get());
                e.release(x);
                p?
            }
        };
        let keep = target.0.and_then(|r| self.live_side_wrapper(e, r)).map(Root::new);
        let id = self.streams.take_id();
        self.streams.reactions.insert(id, Reaction { target: target.0, pipe: target.1, keep, step, settles });
        let ok = self.reaction_function(e, realm, id, true);
        let err = self.reaction_function(e, realm, id, false);
        let out = e.promise_react(self, realm, value.get(), ok.get(), err.get());
        for v in [ok, err, value] {
            e.release(v);
        }
        if E::is_thrown(out.get()) {
            let _sentinel = out.into_raw();
            if let Some(r) = self.streams.reactions.remove(&id) {
                self.drop_reaction(e, r);
            }
            return Err(Thrown);
        }
        e.release(out);
        Ok(())
    }

    fn drop_reaction(&mut self, e: &mut E, r: Reaction<E>) {
        if let Some(k) = r.keep {
            k.release(e);
        }
        if let Some((a, b)) = r.settles {
            a.release(e);
            b.release(e);
        }
    }

    fn reacted(&mut self, e: &mut E, id: u64, ok: bool, v: E::Value) -> Result<(), Thrown> {
        let Some(r) = self.streams.reactions.remove(&id) else { return Ok(()) };
        if let Some((resolve, reject)) = &r.settles {
            let f = if ok { resolve.get() } else { reject.get() };
            let arg = if ok { E::undefined() } else { v };
            let out = e.call(self, f, E::undefined(), &[arg]);
            self.drop_result(e, out);
        }
        let res = match (r.step, r.target) {
            (Step::PipeAction, _) => self.pipe_action_done(e, r.pipe, ok, v),
            (Step::Cancel, _) => Ok(()),
            (step, Some(t)) => self.stream_step(e, t, step, ok, v),
            (_, None) => Ok(()),
        };
        self.drop_reaction(e, r);
        res
    }

    fn stream_step(&mut self, e: &mut E, t: SideRef, step: Step, ok: bool, v: E::Value) -> Result<(), Thrown> {
        match step {
            Step::ReadableStart | Step::Pull => self.readable_settled(e, t, step, ok, v),
            Step::WritableStart | Step::Write | Step::Close | Step::Abort => self.writable_settled(e, t, step, ok, v),
            Step::Cancel | Step::PipeAction => Ok(()),
        }
    }

    /// The reactions and pipes of `realm`, whose window or worker is
    /// going, are dropped: none of them would run. Script elsewhere may
    /// still hold the objects of its streams, whose promises and
    /// functions the host's realm makes from now on.
    pub(crate) fn drop_realm_streams(&mut self, e: &mut E, realm: E::Realm) {
        let pipes: Vec<u64> = self.streams.pipes.iter().filter(|(_, p)| p.realm == realm).map(|(&id, _)| id).collect();
        let reactions: Vec<u64> = (self.streams.reactions.iter())
            .filter(|(_, r)| r.target.map_or_else(|| pipes.contains(&r.pipe), |t| self.stream_realm(t) == realm))
            .map(|(&id, _)| id)
            .collect();
        for id in reactions {
            let r = self.streams.reactions.remove(&id).expect("a listed reaction");
            self.drop_reaction(e, r);
        }
        for id in pipes {
            let p = self.streams.pipes.remove(&id).expect("a listed pipe");
            p.release(e);
        }
        let top = self.realm;
        for v in self.streams.values.values_mut().filter(|v| v.realm == realm) {
            v.realm = top;
        }
    }

    /// Give back every reaction and pipe: the host is closing.
    pub(crate) fn close_streams(&mut self, e: &mut E) {
        for (_, r) in std::mem::take(&mut self.streams.reactions) {
            self.drop_reaction(e, r);
        }
        for (_, p) in std::mem::take(&mut self.streams.pipes) {
            p.release(e);
        }
        for (_, v) in std::mem::take(&mut self.streams.values) {
            for mut m in (*v).members() {
                m.close(e);
            }
        }
    }
}

fn fulfilled<E: Engine>(e: &mut E, h: &mut DomHost<E>, id: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    run(e, h, |e, h| h.reacted(e, id, true, crate::convert::arg::<E>(args, 0)))
}

fn rejected<E: Engine>(e: &mut E, h: &mut DomHost<E>, id: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    run(e, h, |e, h| h.reacted(e, id, false, crate::convert::arg::<E>(args, 0)))
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn fulfilled_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, fulfilled::<E>) }
}

// SAFETY: as for fulfilled_abi
unsafe extern "C" fn rejected_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, rejected::<E>) }
}
