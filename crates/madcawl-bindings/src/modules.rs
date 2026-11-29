//! Module scripts on an engine whose embedding interface loads no
//! modules (JavaScriptCore's C API has no module entry point; its module
//! loader is reachable only through private C++ and Objective-C
//! interfaces). The host keeps the module map and fetches the graph;
//! each module's import and export declarations are read and taken out
//! of its text (`module_parse.rs`), which then runs as a classic script
//! that makes a generator function: called, it hands over getters of its
//! exports and setters of its imports and yields, and its next step runs
//! the body in strict mode (`module_link.rs`). An engine that loads
//! modules itself (`Host::load_imported_module`) replaces all this with
//! the same map and fetches.
//!
//! Each module of the window's document is fetched once per URL, through
//! the embedder as a CORS request with credentials for the same origin
//! (`fetches.rs`); a response that is not 2xx or not a JavaScript MIME
//! type fails the fetch. At most [`MAX_MODULE_FETCHES`] module requests
//! are asked for or awaited at once, and none while the host's requests
//! are all taken; the rest wait in order and start as those end, so a
//! wide graph loads and leaves room for XMLHttpRequest and `fetch()`.
//! At most [`MAX_MODULES`] modules and [`MAX_JOBS`] graphs being loaded
//! are kept per document (a navigation makes a new document with an
//! empty map): past that a module fails as a failed fetch does and an
//! `import()` rejects. An inline module script takes a place for the
//! document's life, as its module stays the referrer of the `import()`
//! calls its functions make, so a long-lived page that inserts more than
//! that many sees the later ones fail. Lexing and lowering run once per
//! module, when it arrives and when its graph is linked; the lowered text
//! is dropped once compiled.
//!
//! Not supported: modules in frames' documents (only the top-level
//! window's document has them), import maps (bare specifiers fail to
//! resolve), `import()` in classic scripts, import attributes (JSON and
//! CSS modules), top-level `await`, live-binding detection through a
//! direct `eval`, and a `{` inside an `extends` expression that is not in
//! parentheses. The temporal dead zone holds only for imports read live.

use std::collections::{HashMap, VecDeque};

use alt_url::Url;
use madcawl_js::{Engine, ErrorKind, Root};

use crate::fetches::{Credentials, FetchRequest, FetchResponse, MAX_IN_FLIGHT, Mode, Owner, Redirect};
use crate::frames::same_origin;
use crate::host::DomHost;
use crate::module_parse::{Parsed, parse};
use crate::scripts::ScriptTask;

pub(crate) const MAX_MODULES: usize = 2048;
pub(crate) const MAX_JOBS: usize = 1024;
pub(crate) const MAX_MODULE_FETCHES: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum State {
    Fetching,
    /// Its fetch failed.
    Failed,
    Parsed,
    Linked,
    Evaluating,
    Evaluated,
    /// It failed to parse, link or evaluate: `error` says why.
    Errored,
}

pub(crate) struct Module<E: Engine> {
    /// What its imports resolve against: the URL its response came
    /// from, or for an inline module script its document's base URL.
    pub url: Url,
    pub state: State,
    pub parsed: Option<Parsed>,
    /// The module of each request.
    pub deps: Vec<u32>,
    /// `None` when script was halted.
    pub error: Option<Root<E>>,
    /// The loader has its namespace object.
    pub namespace: bool,
}

/// Who waits for a module graph to be fetched.
pub(crate) enum Waiter<E: Engine> {
    /// The pending script element with this id (`scripts.rs`).
    Script(u64),
    /// An `import()`, with its promise's resolving functions.
    Import { resolve: Root<E>, reject: Root<E> },
}

pub(crate) struct Modules<E: Engine> {
    pub list: Vec<Module<E>>,
    by_url: HashMap<String, u32>,
    /// The module that stands for every one past the limit.
    over: Option<u32>,
    pub jobs: Vec<(u32, Waiter<E>)>,
    /// The loader's dispatch function (`module_link.rs`), made with the window.
    pub loader: Option<Root<E>>,
    /// Modules whose fetch waits for a request to end, in order.
    pub queue: VecDeque<u32>,
    /// Module requests asked for or awaited.
    fetching: usize,
}

impl<E: Engine> Modules<E> {
    pub(crate) fn new() -> Self {
        let (list, by_url, jobs, queue) = (Vec::new(), HashMap::new(), Vec::new(), VecDeque::new());
        Modules { list, by_url, over: None, jobs, loader: None, queue, fetching: 0 }
    }
}

/// Whether `ty`, a `Content-Type` value, has a JavaScript MIME type essence.
fn is_js_mime(ty: &[u8]) -> bool {
    let essence = ty.split(|&b| b == b';').next().unwrap_or_default();
    let essence = String::from_utf8_lossy(essence);
    crate::scripts::is_js_type(essence.trim_matches([' ', '\t']))
}

/// `spec` resolved against `base`: a URL, or a path from `/`, `./` or
/// `../`; bare names need an import map.
pub(crate) fn resolve_specifier(base: &Url, spec: &str) -> Option<Url> {
    if spec.starts_with('/') || spec.starts_with("./") || spec.starts_with("../") {
        return base.join(spec).ok();
    }
    Url::parse(spec).ok()
}

impl<E: Engine> DomHost<E> {
    fn push_module(&mut self, url: Url, state: State) -> u32 {
        let m = &mut self.modules;
        m.list.push(Module { url, state, parsed: None, deps: Vec::new(), error: None, namespace: false });
        (m.list.len() - 1) as u32
    }

    fn over_limit(&mut self) -> u32 {
        match self.modules.over {
            Some(m) => m,
            None => {
                let m = self.push_module(self.nav.url.clone(), State::Failed);
                self.modules.over = Some(m);
                m
            }
        }
    }

    /// The module of `url`, its fetch started if it is new.
    pub(crate) fn module_for(&mut self, url: Url) -> u32 {
        if let Some(&m) = self.modules.by_url.get(url.as_str()) {
            return m;
        }
        if self.modules.list.len() >= MAX_MODULES {
            return self.over_limit();
        }
        let m = self.push_module(url.clone(), State::Fetching);
        self.modules.by_url.insert(url.as_str().to_owned(), m);
        self.modules.queue.push_back(m);
        self.start_module_fetches();
        m
    }

    /// A module request ended or was cancelled.
    pub(crate) fn module_fetch_ended(&mut self) {
        self.modules.fetching -= 1;
    }

    /// Start the fetches of queued modules while there is room.
    pub(crate) fn start_module_fetches(&mut self) {
        while self.modules.fetching < MAX_MODULE_FETCHES && self.fetches.waiting.len() < MAX_IN_FLIGHT {
            let Some(m) = self.modules.queue.pop_front() else { return };
            self.modules.fetching += 1;
            self.start_module_fetch(m);
        }
    }

    fn start_module_fetch(&mut self, m: u32) {
        let url = self.modules.list[m as usize].url.clone();
        let cross = !same_origin(&url.origin(), &self.origin_of(0));
        let req = FetchRequest {
            id: 0,
            destination: "module",
            method: "GET".to_owned(),
            url: url.as_str().to_owned(),
            headers: Vec::new(),
            body: None,
            initiator: self.initiator_of(0),
            credentials: Credentials::SameOrigin,
            mode: Mode::Cors,
            redirect: Redirect::Follow,
        };
        let local = self.local_response(&req, &url, cross);
        self.start_fetch(req, Owner::Module(m), local);
    }

    /// An inline module script's module, of `text`, its imports resolved
    /// against `base`.
    pub(crate) fn inline_module(&mut self, e: &mut E, text: &str, base: Url) -> u32 {
        if self.modules.list.len() >= MAX_MODULES {
            return self.over_limit();
        }
        let m = self.push_module(base, State::Fetching);
        self.module_source(e, m, text);
        m
    }

    /// The task of module `m`'s fetch that ended with `response`.
    pub(crate) fn module_fetched(&mut self, e: &mut E, m: u32, response: Option<FetchResponse>) {
        let ok = |r: &FetchResponse| {
            let ty = r.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case("content-type"));
            (200..300).contains(&r.status) && ty.is_some_and(|(_, v)| is_js_mime(v))
        };
        self.module_fetch_ended();
        match response.filter(ok) {
            None => self.modules.list[m as usize].state = State::Failed,
            Some(r) => {
                if let Ok(u) = Url::parse(&r.url) {
                    self.modules.list[m as usize].url = u;
                }
                self.module_source(e, m, &String::from_utf8_lossy(&r.body));
            }
        }
        self.check_module_jobs(e);
    }

    /// Module `m`'s text arrived: read it and fetch what it imports.
    fn module_source(&mut self, e: &mut E, m: u32, text: &str) {
        let parsed = match parse(text) {
            Ok(p) => p,
            Err(why) => {
                let msg = format!("{why} ({})", self.modules.list[m as usize].url.as_str());
                return self.module_error(e, m, ErrorKind::Syntax, &msg);
            }
        };
        let base = self.modules.list[m as usize].url.clone();
        let mut urls = Vec::with_capacity(parsed.requests.len());
        for spec in &parsed.requests {
            match resolve_specifier(&base, spec) {
                Some(u) => urls.push(u),
                None => return self.module_error(e, m, ErrorKind::Type, &format!("Failed to resolve module specifier \"{spec}\"")),
            }
        }
        let deps = urls.into_iter().map(|u| self.module_for(u)).collect();
        let module = &mut self.modules.list[m as usize];
        (module.parsed, module.deps, module.state) = (Some(parsed), deps, State::Parsed);
    }

    fn module_error(&mut self, e: &mut E, m: u32, kind: ErrorKind, msg: &str) {
        let x = self.error_value(e, kind, msg);
        let module = &mut self.modules.list[m as usize];
        (module.error, module.state) = (Some(Root::new(x)), State::Errored);
    }

    /// Wait for module `root`'s graph to be fetched; a task looks at once.
    pub(crate) fn add_module_job(&mut self, root: u32, w: Waiter<E>) {
        self.modules.jobs.push((root, w));
        self.event_loop.tasks.push_back(crate::event_loop::Task::Script(ScriptTask::Modules));
    }

    pub(crate) fn close_modules(&mut self, e: &mut E) {
        for m in std::mem::take(&mut self.modules.list) {
            if let Some(x) = m.error {
                x.release(e);
            }
        }
        for (_, w) in std::mem::take(&mut self.modules.jobs) {
            if let Waiter::Import { resolve, reject } = w {
                resolve.release(e);
                reject.release(e);
            }
        }
        if let Some(l) = self.modules.loader.take() {
            l.release(e);
        }
        self.modules.by_url.clear();
        self.modules.queue.clear();
        self.modules.fetching = 0;
    }
}
