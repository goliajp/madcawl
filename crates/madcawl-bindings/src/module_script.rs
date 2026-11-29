//! Module script elements and `import()` (`modules.rs` keeps the map).
//!
//! A module script waits as a `defer` script does when the parser made
//! it, in order when script made it with `async` set to false, and as
//! soon as possible otherwise; it is ready once its whole graph is
//! fetched. It then runs with no `document.currentScript`: a fetch that
//! failed fires `error` at the element, an error parsing, linking or
//! running the graph is reported, and one from a file fires `load` after.

use madcawl_dom::NodeId;
use madcawl_js::{Bound, Engine, ErrorKind, HostFn, Owned, Root};
use madcawl_str::{DomString, atom};

use crate::convert::{Any, Thrown, arg, plain, run};
use crate::event::Target;
use crate::host::DomHost;
use crate::modules::{MAX_JOBS, State, Waiter, resolve_specifier};
use crate::scripts::{Fetch, Wait};

impl<E: Engine> DomHost<E> {
    /// Prepare module script `el`, with `src` if it has one, as the
    /// standard's "prepare the script element" goes on for a module.
    pub(crate) fn prepare_module(&mut self, e: &mut E, el: NodeId, src: Option<String>, parser_made: bool, force_async: bool) {
        let has_async = self.dom.attribute(el, atom!("async")).is_some();
        let wait = match () {
            _ if has_async => Wait::Soon,
            _ if parser_made => Wait::Defer,
            _ if !force_async => Wait::InOrder,
            _ => Wait::Soon,
        };
        let base = self.base_url(self.dom.owner_document(el)).clone();
        let root = match &src {
            None => {
                let text = crate::scripts::text(&self.child_text(el));
                Some(self.inline_module(e, &text, base))
            }
            Some(s) => base.join(s).ok().filter(|_| !s.is_empty()).map(|u| self.module_for(u)),
        };
        let url = DomString::from_wtf8(src.as_deref().unwrap_or("inline").as_bytes());
        let Some(root) = root else {
            // a src that is empty or does not parse fails without a fetch
            self.add_pending(e, el, url, Wait::Soon, Fetch::Fail);
            return;
        };
        let id = self.add_pending(e, el, url, wait, Fetch::Module(root, src.is_some()));
        self.add_module_job(root, Waiter::Script(id));
    }

    /// Run module script `el`: its graph was fetched (`ok`) or not.
    pub(crate) fn execute_module(&mut self, e: &mut E, el: NodeId, ok: bool, root: u32, external: bool) {
        self.settle(e);
        let held = self.dom.hold(el);
        if !ok {
            self.fire_simple(e, Target::Node(el), atom!("error"), false);
        } else {
            if let Err(Some(x)) = self.run_module_graph(e, root) {
                madcawl_js::Host::report_exception(self, e, x);
            }
            if e.in_script() {
                self.settle(e);
            } else {
                self.finish_task(e, plain::<E>(E::undefined()));
            }
            if external {
                self.fire_simple(e, Target::Node(el), atom!("load"), false);
            }
        }
        self.dom.let_go(held);
        self.settle(e);
    }

    /// The task that hands fetched graphs to who waits for them.
    pub(crate) fn module_jobs_task(&mut self, e: &mut E) {
        self.check_module_jobs(e);
        self.finish_task(e, plain::<E>(E::undefined()));
    }

    /// Whether every module of `root`'s graph was fetched: `None` while
    /// some is awaited, `Some(false)` when some fetch failed.
    fn graph_fetched(&self, root: u32) -> Option<bool> {
        let mut seen = vec![false; self.modules.list.len()];
        let mut stack = vec![root];
        let mut failed = false;
        while let Some(m) = stack.pop() {
            if std::mem::replace(&mut seen[m as usize], true) {
                continue;
            }
            let module = &self.modules.list[m as usize];
            match module.state {
                State::Fetching => return None,
                State::Failed => failed = true,
                _ => stack.extend(module.deps.iter().copied()),
            }
        }
        Some(!failed)
    }

    /// Hand each graph that is fetched to whoever waits for it, in the
    /// order they asked.
    pub(crate) fn check_module_jobs(&mut self, e: &mut E) {
        let mut i = 0;
        while i < self.modules.jobs.len() {
            let Some(ok) = self.graph_fetched(self.modules.jobs[i].0) else {
                i += 1;
                continue;
            };
            let (root, w) = self.modules.jobs.remove(i);
            match w {
                Waiter::Script(id) => self.script_fetched(id, ok.then(DomString::empty)),
                Waiter::Import { resolve, reject } => self.settle_import(e, root, ok, resolve, reject),
            }
        }
    }

    /// The function the loader calls for `import(specifier)` in module
    /// `referrer`.
    pub(crate) fn import_function(&mut self, e: &mut E) -> Owned<E::Value> {
        // SAFETY: the function reads its context as E and DomHost<E>
        let bound = unsafe { Bound::<HostFn, E, DomHost<E>>::host_fn(import_abi::<E>) };
        e.new_function(self.realm, "import", 2, bound, 0)
    }

    /// Start `import()` of `spec` from module `referrer`, settling `d`.
    fn start_import(&mut self, e: &mut E, referrer: u32, spec: E::Value, resolve: Root<E>, reject: Root<E>) -> Result<(), Thrown> {
        let Some(spec) = e.to_string(self, spec) else {
            let x = e.take_exception().ok_or(Thrown)?;
            self.reject_now(e, x, resolve, reject);
            return Ok(());
        };
        let spec = crate::scripts::text(&spec);
        let base = &self.modules.list[referrer as usize].url;
        let url = match resolve_specifier(base, &spec) {
            Some(u) if self.modules.jobs.len() < MAX_JOBS => u,
            got => {
                let msg = if got.is_some() { "too many modules are being loaded".to_owned() } else { format!("Failed to resolve module specifier \"{spec}\"") };
                let x = self.error_value(e, ErrorKind::Type, &msg);
                self.reject_now(e, x, resolve, reject);
                return Ok(());
            }
        };
        let root = self.module_for(url);
        self.add_module_job(root, Waiter::Import { resolve, reject });
        Ok(())
    }

    fn reject_now(&mut self, e: &mut E, x: Owned<E::Value>, resolve: Root<E>, reject: Root<E>) {
        let r = e.call(self, reject.get(), E::undefined(), &[x.get()]);
        self.drop_result(e, r);
        e.release(x);
        resolve.release(e);
        reject.release(e);
    }
}

fn import<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    run(e, h, |e, h| {
        let realm = h.caller_realm(e)?;
        let d = e.new_promise(realm).ok_or(Thrown)?;
        let referrer = e.as_number(arg::<E>(args, 1)).expect("the loader passes the referrer's index") as u32;
        let (resolve, reject) = (Root::new(d.resolve), Root::new(d.reject));
        match h.start_import(e, referrer, arg::<E>(args, 0), resolve, reject) {
            Ok(()) => Ok(Any(d.promise)),
            Err(t) => {
                e.release(d.promise);
                Err(t)
            }
        }
    })
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn import_abi<E: Engine>(ctx: *mut madcawl_js::Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, import::<E>) }
}
