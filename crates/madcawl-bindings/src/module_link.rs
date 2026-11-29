//! Linking and evaluating a fetched module graph (`modules.rs`).
//!
//! Each module not linked yet is lowered (`module_lower::lower`), its
//! body compiled on its own as a generator function's, then compiled
//! inside a classic script and called: its getters and setters go to
//! the loader (`module_loader.js`, one per realm), and each import is
//! bound to the binding it resolves to, through `export *` and re-exports.
//! An import is a local copy that the loader sets at linking and again
//! when the exporting module has run, which is exact for a binding that
//! never changes after its declaration and is read only once its module
//! ran. Otherwise (the two modules are in one cycle, or the exporter may
//! assign the binding later) the importer reads all its imports live
//! through a `with` object of getters, which also keeps the temporal dead
//! zone; that slows the module's free names, globals included, so it is
//! kept for those modules. A module that may assign one of its imports
//! reads them live too, so the assignment throws a TypeError. Modules
//! run in depth-first post-order of their imports; an error thrown in one
//! is the error of every module on the way to it.

use madcawl_js::{Engine, ErrorKind, Owned, Root, ScriptOrigin};
use madcawl_str::DomString;

use crate::convert::plain;
use crate::host::DomHost;
use crate::module_lower::lower;
use crate::module_names::{Binding, Found};
use crate::module_parse::ImportName;
use crate::modules::State;

const LOADER: &str = include_str!("module_loader.js");

/// Why a graph did not run: the error, or `None` when script was halted.
pub(crate) type Failure<E> = Option<Owned<<E as Engine>::Value>>;

impl<E: Engine> DomHost<E> {
    fn mark_errored(&mut self, e: &mut E, m: u32, x: Option<E::Value>) {
        let x = x.map(|v| Root::new(e.retain(v)));
        let module = &mut self.modules.list[m as usize];
        if let Some(old) = std::mem::replace(&mut module.error, x) {
            old.release(e);
        }
        module.state = State::Errored;
    }

    /// Module `m`'s error, with a count for the caller.
    fn error_of(&mut self, e: &mut E, m: u32) -> Failure<E> {
        self.modules.list[m as usize].error.as_ref().map(|x| e.retain(x.get()))
    }

    /// Make the realm's loader (`module_loader.js`) before any page
    /// script runs, so the built-ins it keeps are the realm's own. An
    /// engine that runs no scripts gets none, and runs no module.
    pub(crate) fn install_module_loader(&mut self, e: &mut E) {
        let url = DomString::from_wtf8(b"module-loader");
        let f = e.evaluate(self, self.realm, &DomString::from_wtf8(LOADER.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
        if E::is_thrown(f.get()) {
            return self.drop_result(e, f);
        }
        let import = self.import_function(e);
        let l = e.call(self, f.get(), E::undefined(), &[import.get()]);
        e.release(f);
        e.release(import);
        assert!(!E::is_thrown(l.get()), "making the module loader");
        self.modules.loader = Some(Root::new(l));
    }

    /// `r`, or what it threw.
    pub(crate) fn thrown(&mut self, e: &mut E, r: Owned<E::Value>) -> Result<Owned<E::Value>, Failure<E>> {
        if !E::is_thrown(r.get()) {
            return Ok(r);
        }
        let _sentinel = r.into_raw();
        Err(e.take_exception())
    }

    pub(crate) fn call_loader(&mut self, e: &mut E, op: u8, i: u32, args: [E::Value; 4]) -> Result<Owned<E::Value>, Failure<E>> {
        let Some(l) = self.modules.loader.as_ref().map(Root::get) else {
            return Err(Some(self.error_value(e, ErrorKind::Type, "this engine runs no module")));
        };
        let [a, b, c, d] = args;
        let r = e.call(self, l, E::undefined(), &[E::number(f64::from(op)), E::number(f64::from(i)), a, b, c, d]);
        self.thrown(e, r)
    }

    /// Link `root`'s graph, then run it.
    pub(crate) fn run_module_graph(&mut self, e: &mut E, root: u32) -> Result<(), Failure<E>> {
        self.link(e, root)?;
        self.evaluate_graph(e, root)
    }

    /// The modules of `root`'s graph that are not linked yet, in
    /// depth-first post-order, or the first error found in the graph.
    fn unlinked(&mut self, e: &mut E, root: u32) -> Result<Vec<u32>, Failure<E>> {
        let mut seen = vec![false; self.modules.list.len()];
        let (mut order, mut stack) = (Vec::new(), vec![(root, 0usize)]);
        seen[root as usize] = true;
        while let Some((m, next)) = stack.pop() {
            let module = &self.modules.list[m as usize];
            match module.state {
                State::Errored => return Err(self.error_of(e, m)),
                State::Parsed => {}
                State::Failed | State::Fetching => {
                    let x = self.error_value(e, ErrorKind::Type, "a module of the graph was not fetched");
                    return Err(Some(x));
                }
                _ => continue,
            }
            if let Some(&d) = module.deps.get(next) {
                stack.push((m, next + 1));
                if !std::mem::replace(&mut seen[d as usize], true) {
                    stack.push((d, 0));
                }
            } else {
                order.push(m);
            }
        }
        Ok(order)
    }

    /// What each import of `order` resolves to, or the first that
    /// resolves to nothing, as a SyntaxError.
    fn resolve_imports(&mut self, e: &mut E, order: &[u32]) -> Result<Vec<(u32, usize, Binding)>, Failure<E>> {
        let mut binds = Vec::new();
        for &m in order {
            let p = self.modules.list[m as usize].parsed.as_ref().expect("a parsed module");
            let wanted: Vec<(usize, ImportName)> = p.imports.iter().map(|i| (i.req, i.name.clone())).collect();
            for (k, (req, name)) in wanted.into_iter().enumerate() {
                let dep = self.dep(m, req);
                let b = match &name {
                    ImportName::Namespace => Found::Yes(Binding::Namespace(dep)),
                    ImportName::Named(n) => self.resolve(dep, n, &mut Vec::new()),
                };
                if let Found::Yes(b) = b {
                    binds.push((m, k, b));
                    continue;
                }
                let p = self.modules.list[m as usize].parsed.as_ref().expect("a parsed module");
                let n = match &name {
                    ImportName::Named(n) => n.as_str(),
                    ImportName::Namespace => "*",
                };
                let msg = format!("The requested module '{}' does not provide an export named '{n}'", p.requests[req]);
                let x = self.error_value(e, ErrorKind::Syntax, &msg);
                self.mark_errored(e, m, Some(x.get()));
                return Err(Some(x));
            }
        }
        Ok(binds)
    }

    /// Link the modules of `root`'s graph that are not linked yet.
    fn link(&mut self, e: &mut E, root: u32) -> Result<(), Failure<E>> {
        let order = self.unlinked(e, root)?;
        let binds = self.resolve_imports(e, &order)?;
        let cycles = crate::module_order::cycles(&order, |m| self.modules.list[m as usize].deps.clone());
        let changes = |owner: u32, g: usize| self.modules.list[owner as usize].parsed.as_ref().is_some_and(|p| p.locals[g].1);
        let assigns = |m: u32| self.modules.list[m as usize].parsed.as_ref().is_some_and(|p| p.assigns_import);
        let live = |m: u32| assigns(m) || binds.iter().any(|&(i, _, b)| matches!(b, Binding::Local(o, g) if i == m && (cycles.same(m, o) || changes(o, g))));
        let live: Vec<bool> = order.iter().map(|&m| live(m)).collect();
        for (&m, &live) in order.iter().zip(&live) {
            self.instantiate(e, m, live)?;
        }
        for (m, k, b) in binds {
            self.bind(e, m, k, b)?;
        }
        for &m in &order {
            let module = &mut self.modules.list[m as usize];
            module.state = State::Linked;
            if let Some(p) = module.parsed.as_mut() {
                p.body = String::new();
            }
        }
        Ok(())
    }

    /// Compile module `m` and hand its function to the loader. Its body
    /// is compiled on its own first, with the GeneratorFunction
    /// constructor, so that text the lexer read otherwise than the engine
    /// can only make that compile fail, never close the function the script
    /// wraps it in and run outside it. The script then compiles the same
    /// body in the same grammar (a strict generator), with the module's
    /// URL and lines.
    fn instantiate(&mut self, e: &mut E, m: u32, live: bool) -> Result<(), Failure<E>> {
        let module = &self.modules.list[m as usize];
        let low = lower(module.parsed.as_ref().expect("a parsed module"), live);
        let url = DomString::from_wtf8(module.url.as_str().as_bytes());
        let u = e.string(url.clone());
        let body = e.string(DomString::from_wtf8(low.body.as_bytes()));
        let checked = self.call_loader(e, 5, m, [body.get(), u.get(), E::undefined(), E::undefined()]);
        e.release(body);
        drop(low.body);
        let made = checked.and_then(|r| {
            e.release(r);
            let f = e.evaluate(self, self.realm, &DomString::from_wtf8(low.script.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
            self.thrown(e, f)
        });
        let made = made.and_then(|f| {
            let r = self.call_loader(e, 0, m, [f.get(), u.get(), E::boolean(live), E::undefined()]);
            e.release(f);
            r
        });
        e.release(u);
        match made {
            Ok(r) => {
                e.release(r);
                Ok(())
            }
            Err(x) => {
                self.mark_errored(e, m, x.as_ref().map(Owned::get));
                Err(x)
            }
        }
    }

    fn bind(&mut self, e: &mut E, m: u32, k: usize, b: Binding) -> Result<(), Failure<E>> {
        let (owner, g) = match b {
            Binding::Local(owner, g) => (owner, g as f64),
            Binding::Namespace(n) => {
                let ns = self.namespace(e, n)?;
                e.release(ns);
                (n, -1.0)
            }
        };
        let local = self.modules.list[m as usize].parsed.as_ref().expect("a parsed module").imports[k].local.clone();
        let name = e.string(DomString::from_wtf8(local.as_bytes()));
        let r = self.call_loader(e, 1, m, [E::number(k as f64), E::number(f64::from(owner)), E::number(g), name.get()]);
        e.release(name);
        e.release(r?);
        Ok(())
    }

    /// Run `root`'s linked graph: each module once its imports ran.
    fn evaluate_graph(&mut self, e: &mut E, root: u32) -> Result<(), Failure<E>> {
        let mut stack = vec![(root, 0usize)];
        match self.modules.list[root as usize].state {
            State::Evaluated | State::Evaluating => return Ok(()),
            State::Errored => return Err(self.error_of(e, root)),
            _ => self.modules.list[root as usize].state = State::Evaluating,
        }
        while let Some(&(m, next)) = stack.last() {
            if let Some(&d) = self.modules.list[m as usize].deps.get(next) {
                stack.last_mut().expect("a module").1 += 1;
                match self.modules.list[d as usize].state {
                    State::Linked => {
                        self.modules.list[d as usize].state = State::Evaluating;
                        stack.push((d, 0));
                    }
                    State::Errored => {
                        let x = self.error_of(e, d);
                        return Err(self.fail_stack(e, &stack, x));
                    }
                    _ => {}
                }
                continue;
            }
            match self.call_loader(e, 2, m, [E::undefined(); 4]) {
                Ok(r) => {
                    e.release(r);
                    self.modules.list[m as usize].state = State::Evaluated;
                    stack.pop();
                }
                Err(x) => return Err(self.fail_stack(e, &stack, x)),
            }
        }
        Ok(())
    }

    fn fail_stack(&mut self, e: &mut E, stack: &[(u32, usize)], x: Failure<E>) -> Failure<E> {
        for &(m, _) in stack {
            self.mark_errored(e, m, x.as_ref().map(Owned::get));
        }
        x
    }

    /// An `import()` of `root` can settle: its graph was fetched (`ok`) or
    /// some fetch failed.
    pub(crate) fn settle_import(&mut self, e: &mut E, root: u32, ok: bool, resolve: Root<E>, reject: Root<E>) {
        let out = if ok {
            self.run_module_graph(e, root).and_then(|()| self.namespace(e, root))
        } else {
            let msg = format!("Failed to fetch dynamically imported module: {}", self.modules.list[root as usize].url.as_str());
            Err(Some(self.error_value(e, ErrorKind::Type, &msg)))
        };
        let (f, v) = match out {
            Ok(ns) => (resolve.get(), ns),
            Err(Some(x)) => (reject.get(), x),
            Err(None) => (reject.get(), plain::<E>(E::undefined())),
        };
        let r = e.call(self, f, E::undefined(), &[v.get()]);
        self.drop_result(e, r);
        e.release(v);
        resolve.release(e);
        reject.release(e);
    }
}
