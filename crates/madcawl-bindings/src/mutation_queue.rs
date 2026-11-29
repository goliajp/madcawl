//! Mutation records queued from the DOM's record of changes and handed to
//! the observers in a microtask (`mutation.rs`).

use std::rc::Rc;

use madcawl_dom::{NodeId, ScriptChange, ScriptMutation};
use madcawl_html::AttrNamespace;
use madcawl_js::{Bound, Ctx, Engine, Halt, Host, HostFn, Member, Owned, Root};
use madcawl_str::DomString;

use crate::event::Target;
use crate::host::DomHost;
use crate::mutation::{Kind, MAX_RECORDS, MutationSide, Record, Registration};
use crate::side::{SideData, SideRef};

impl<E: Engine> DomHost<E> {
    /// Queue the records of the changes the DOM recorded since the last
    /// call, and the microtask that delivers them: after every call into
    /// the host and at every checkpoint.
    #[inline]
    pub(crate) fn queue_mutation_records(&mut self, e: &mut E) {
        if self.dom.has_script_mutations() {
            self.queue_records_now(e);
        }
    }

    #[cold]
    #[inline(never)]
    fn queue_records_now(&mut self, e: &mut E) {
        let (mut log, mut hits) = (std::mem::take(&mut self.mutations.log), std::mem::take(&mut self.mutations.hits));
        self.mutations.dropped += self.dom.take_script_mutations(&mut log, &mut hits);
        for m in &log {
            self.queue_record(e, m, &hits[m.hits.clone()]);
        }
        log.clear();
        (self.mutations.log, self.mutations.hits) = (log, hits);
        if !self.mutations.pending.is_empty() && !self.mutations.queued && !self.closed {
            self.queue_notify(e);
        }
    }

    /// Microtasks run until none is left, with the mutation records the
    /// ones before queued: a checkpoint.
    pub(crate) fn run_microtasks_and_records(&mut self, e: &mut E) {
        loop {
            self.queue_mutation_records(e);
            e.run_microtasks(self);
            if !self.dom.has_script_mutations() || e.halt() != Halt::Running {
                break;
            }
        }
    }

    /// The DOM Standard's "queue a mutation record" for change `m`, whose
    /// target and observed ancestors are `hit`, nearest first.
    fn queue_record(&mut self, e: &mut E, m: &ScriptMutation, hit: &[NodeId]) {
        if let ScriptChange::Removed { node, .. } = m.change {
            self.add_transients(e, node, hit);
        }
        let mut interested: Vec<(SideRef, Option<DomString>)> = Vec::new();
        for &a in hit {
            for r in self.mutations.regs.get(&a.index()).into_iter().flatten() {
                let o = &r.options;
                if a != m.target && !o.subtree {
                    continue;
                }
                let old = match &m.change {
                    ScriptChange::Added { .. } | ScriptChange::Removed { .. } if o.child_list => None,
                    ScriptChange::Attribute { ns, local, old } if o.attributes => {
                        let listed = o.filter.as_ref().is_none_or(|f| *ns == AttrNamespace::None && f.contains(&local.to_dom_string()));
                        if !listed {
                            continue;
                        }
                        old.clone().filter(|_| o.attribute_old)
                    }
                    ScriptChange::Text { old } if o.character_data => o.character_data_old.then(|| old.clone()),
                    _ => continue,
                };
                match interested.iter_mut().find(|(x, _)| *x == r.observer) {
                    Some((_, was)) if old.is_some() => *was = old,
                    Some(_) => {}
                    None => interested.push((r.observer, old)),
                }
            }
        }
        for (observer, old) in interested {
            self.enqueue_record(e, observer, m, old);
        }
    }

    /// A node taken out of an observed subtree is observed by the
    /// subtree's observers until they are next notified.
    fn add_transients(&mut self, e: &mut E, node: NodeId, hit: &[NodeId]) {
        let mut add: Vec<(SideRef, Rc<crate::mutation::Options>, u32)> = Vec::new();
        for &a in hit {
            let regs = self.mutations.regs.get(&a.index()).into_iter().flatten();
            add.extend(regs.filter(|r| r.options.subtree).map(|r| (r.observer, r.options.clone(), a.index())));
        }
        if add.is_empty() && !self.mutations.regs.contains_key(&node.index()) {
            // marked as it left: no observer watches it after all
            return self.dom.set_script_observed(node, false);
        }
        for (observer, options, source) in add {
            if self.make_pending(e, observer) {
                let reg = Registration { observer, options, source: Some(source), keep: Member::empty() };
                self.mutations.regs.entry(node.index()).or_default().push(reg);
            }
        }
    }

    fn enqueue_record(&mut self, e: &mut E, observer: SideRef, m: &ScriptMutation, old: Option<DomString>) {
        if !self.make_pending(e, observer) {
            return;
        }
        if let Some(i) = self.joined_record(observer, m) {
            return self.join_record(observer, i, m);
        }
        if self.queue_mut(observer).len() >= MAX_RECORDS {
            self.mutations.dropped += 1;
            return;
        }
        let mut hold = |n: NodeId| self.hold_target(Target::Node(n));
        let (mut added, mut removed) = (Vec::new(), Vec::new());
        let (kind, prev, next, name, ns) = match &m.change {
            ScriptChange::Added { node, prev, next } | ScriptChange::Removed { node, prev, next } => {
                let into = if matches!(m.change, ScriptChange::Added { .. }) { &mut added } else { &mut removed };
                into.push(hold(*node));
                (Kind::ChildList, prev.map(&mut hold), next.map(&mut hold), None, None)
            }
            ScriptChange::Attribute { ns, local, .. } => {
                let uri = crate::impls::attr::NAMESPACES.iter().find(|(n, _)| n == ns).map(|(_, u)| DomString::from_wtf8(u.as_bytes()));
                (Kind::Attributes, None, None, Some(local.to_dom_string()), uri)
            }
            ScriptChange::Text { .. } => (Kind::CharacterData, None, None, None, None),
        };
        let target = hold(m.target);
        let op = if kind == Kind::ChildList { m.op } else { 0 };
        self.queue_mut(observer).push(Record { kind, target, added, removed, prev, next, name, ns, old, op });
    }

    /// The record of `observer`'s queue that childList change `m` joins:
    /// one of the same operation at the same target, among the records of
    /// that operation at the end of the queue.
    fn joined_record(&mut self, observer: SideRef, m: &ScriptMutation) -> Option<usize> {
        if m.op == 0 {
            return None;
        }
        let q = self.queue_mut(observer);
        let mut same_op = q.iter().enumerate().rev().take_while(|(_, r)| r.op == m.op);
        same_op.find(|(_, r)| r.target.target() == Target::Node(m.target)).map(|(i, _)| i)
    }

    /// Add the node of childList change `m` to record `i`, whose next
    /// sibling becomes the change's: the standard's one record of the
    /// operation, its previous sibling that of the first change.
    fn join_record(&mut self, observer: SideRef, i: usize, m: &ScriptMutation) {
        let (ScriptChange::Added { node, next, .. } | ScriptChange::Removed { node, next, .. }) = m.change else {
            unreachable!("a childList change")
        };
        let node = self.hold_target(Target::Node(node));
        let next = next.map(|n| self.hold_target(Target::Node(n)));
        let r = &mut self.queue_mut(observer)[i];
        let into = if matches!(m.change, ScriptChange::Added { .. }) { &mut r.added } else { &mut r.removed };
        into.push(node);
        if let Some(old) = std::mem::replace(&mut r.next, next) {
            self.let_go_held(old);
        }
    }

    fn queue_notify(&mut self, e: &mut E) {
        let job = match &self.mutations.job {
            Some(j) => e.retain(j.get()),
            None => {
                // SAFETY: the job reads its context as E and DomHost<E>
                let bound = unsafe { Bound::<HostFn, E, DomHost<E>>::host_fn(notify_abi::<E>) };
                let f = e.new_function(self.realm, "", 0, bound, 0);
                let job = e.retain(f.get());
                self.mutations.job = Some(Root::new(f));
                job
            }
        };
        self.mutations.queued = true;
        e.enqueue_microtask(self.realm, job, crate::convert::plain::<E>(E::undefined()));
    }

    /// The DOM Standard's "notify mutation observers", in the order the
    /// observers were made.
    fn notify_observers(&mut self, e: &mut E) {
        self.queue_mutation_records(e);
        self.mutations.queued = false;
        let mut pending = std::mem::take(&mut self.mutations.pending);
        pending.sort_by_key(|(r, _)| self.observer_number(*r));
        for (r, root) in pending {
            let records = self.take_queue(r);
            self.drop_registrations(e, |reg| reg.observer == r && reg.source.is_some());
            if records.is_empty() || e.halt() != Halt::Running {
                self.let_go_records(records);
            } else {
                self.deliver(e, r, records);
            }
            root.release(e);
        }
    }

    /// Call observer `r`'s callback with `records`.
    fn deliver(&mut self, e: &mut E, r: SideRef, records: Vec<Record>) {
        let callback = self.details.get(&r).and_then(Member::get).expect("a pending observer's wrapper holds its callback");
        let f = e.retain(callback);
        let items: Vec<Owned<E::Value>> = records
            .into_iter()
            .map(|rec| {
                let s = self.sides.add(SideData::Mutation(Box::new(MutationSide::Record(rec, None, None))));
                self.wrap_side(e, s)
            })
            .collect();
        let array = crate::convert::array_of(e, self, items);
        let this = self.wrap_side(e, r);
        let res = e.call(self, f.get(), this.get(), &[array.get(), this.get()]);
        e.release(f);
        e.release(array);
        e.release(this);
        if !E::is_thrown(res.get()) {
            return e.release(res);
        }
        let _sentinel = res.into_raw();
        if e.halt() == Halt::Running
            && let Some(x) = e.take_exception()
        {
            self.report_exception(e, x);
        }
    }
}

fn notify<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: u64, _: E::Value, _: &[E::Value]) -> Owned<E::Value> {
    h.notify_observers(e);
    crate::convert::plain::<E>(E::undefined())
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn notify_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, notify::<E>) }
}
