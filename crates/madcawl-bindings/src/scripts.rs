//! Script elements: HTML's "prepare the script element" for classic
//! scripts, their sources fetched by the embedder, and the four places a
//! script with a source waits until it runs: the parser's pending
//! parsing-blocking script, the scripts that run when parsing is done
//! (`defer`), those that run in order as soon as possible (inserted by
//! script with `async` false) and those that run as soon as possible.
//!
//! A source is asked for by an id: the embedder takes the requests
//! ([`DomHost::take_script_requests`]), fetches each URL as written,
//! resolved against the document's, and hands back the text, or `None`
//! when the fetch failed ([`DomHost::script_fetched`]); that queues a
//! task. A host with a [`Loader`] fetches at once instead.
//!
//! Module scripts go to `module_script.rs`; a classic script with
//! `nomodule` does not run. Import maps are not run, and nothing marks a
//! script element as parser-made until its end tag is reached. Not done
//! yet: `for` and `event` (ignored), and the children changed steps when
//! a script's text changes in place.

use std::collections::{HashMap, VecDeque};

use madcawl_dom::{HeldNode, NodeId, NodeKind};
use madcawl_js::{Engine, Root};
use madcawl_str::{DomString, atom};

use crate::host::DomHost;
use crate::parse::{Loader, Parser};

/// The host's own tasks.
pub(crate) enum ScriptTask {
    /// The source of the script with this id arrived (or failed).
    Fetched(u64),
    /// Fire `DOMContentLoaded` at the document.
    ContentLoaded,
    /// Fire `load` at the window.
    Load,
    /// The next document of the navigable of this window is here
    /// (`frames.rs`).
    Frame(u64),
    /// Module graphs may be fetched (`modules.rs`).
    Modules,
}

/// Where a script with a source waits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Wait {
    Blocking,
    Defer,
    InOrder,
    Soon,
}

/// How far the document has loaded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    /// No document is being loaded.
    Idle,
    Parsing,
    /// Parsing is done; the `defer` scripts run.
    Deferring,
    ContentLoadedQueued,
    /// `DOMContentLoaded` fired; the other scripts are awaited.
    ContentLoaded,
    LoadQueued,
    Complete,
}

pub(crate) struct Pending<E: Engine> {
    pub el: HeldNode,
    /// The element's wrapper, on an engine that keeps wrappers by reach:
    /// its listeners live on it, and the element may have left every
    /// tree before its script runs.
    pub wrapper: Option<Root<E>>,
    pub url: DomString,
    pub wait: Wait,
    /// `None` until the fetch ends, then the source or `None`.
    pub result: Option<Option<DomString>>,
    /// A module script's module, and whether it has a `src`.
    pub module: Option<(u32, bool)>,
}

/// How a pending script gets its source.
pub(crate) enum Fetch {
    Classic,
    /// It fails, as a task.
    Fail,
    /// Its module graph is fetched (`modules.rs`).
    Module(u32, bool),
}

/// A script element's flags from the standard. An element with no
/// entry has the defaults: not started, not parser-made, force async.
#[derive(Clone, Copy)]
pub(crate) struct Flags {
    pub started: bool,
    pub parser: bool,
    pub force_async: bool,
}

const DEFAULT: Flags = Flags { started: false, parser: false, force_async: true };

pub(crate) struct Scripts<E: Engine> {
    /// The parser, from `parse_document` until it is done.
    pub parser: Option<Box<Parser>>,
    pub loader: Option<Loader>,
    /// By node index; an entry goes when its node is freed.
    pub flags: HashMap<u32, Flags>,
    pub pending: HashMap<u64, Pending<E>>,
    pub blocking: Option<u64>,
    pub defer: VecDeque<u64>,
    pub in_order: VecDeque<u64>,
    /// How many of `pending` wait as soon as possible.
    pub soon: usize,
    pub requests: Vec<(u64, DomString)>,
    next_id: u64,
    pub current: Option<NodeId>,
    pub phase: Phase,
}

impl<E: Engine> Scripts<E> {
    pub(crate) fn new() -> Self {
        Scripts {
            parser: None,
            loader: None,
            flags: HashMap::new(),
            pending: HashMap::new(),
            blocking: None,
            defer: VecDeque::new(),
            in_order: VecDeque::new(),
            soon: 0,
            requests: Vec::new(),
            next_id: 1,
            current: None,
            phase: Phase::Idle,
        }
    }

    pub(crate) fn flags(&self, el: NodeId) -> Flags {
        self.flags.get(&el.index()).copied().unwrap_or(DEFAULT)
    }

    pub(crate) fn is_ready(&self, id: u64) -> bool {
        self.pending.get(&id).is_some_and(|p| p.result.is_some())
    }
}

/// Whether `n` is an HTML `script` element.
pub(crate) fn is_script(dom: &madcawl_dom::Dom, n: NodeId) -> bool {
    dom.namespace(n) == Some(madcawl_html::Namespace::Html) && dom.local_name(n) == Some(atom!("script"))
}

/// A JavaScript MIME type essence, ASCII case-insensitive.
pub(crate) fn is_js_type(t: &str) -> bool {
    const TYPES: [&str; 16] = [
        "application/ecmascript", "application/javascript", "application/x-ecmascript", "application/x-javascript",
        "text/ecmascript", "text/javascript", "text/javascript1.0", "text/javascript1.1", "text/javascript1.2",
        "text/javascript1.3", "text/javascript1.4", "text/javascript1.5", "text/jscript", "text/livescript",
        "text/x-ecmascript", "text/x-javascript",
    ];
    TYPES.iter().any(|x| x.eq_ignore_ascii_case(t))
}

pub(crate) fn text(s: &DomString) -> String {
    let mut b = Vec::new();
    s.write_wtf8(&mut b);
    String::from_utf8_lossy(&b).into_owned()
}

impl<E: Engine> DomHost<E> {
    fn script_attr(&self, el: NodeId, name: madcawl_str::Atom) -> Option<String> {
        self.dom.attribute(el, name).map(text)
    }

    /// What the element's `type` and `language` make it: a classic
    /// script (false), a module script (true), or neither.
    fn script_type(&self, el: NodeId) -> Option<bool> {
        match self.script_attr(el, atom!("type")) {
            Some(t) if !t.is_empty() => {
                let t = t.trim_matches([' ', '\t', '\n', '\x0c', '\r']);
                if t.eq_ignore_ascii_case("module") { Some(true) } else { is_js_type(t).then_some(false) }
            }
            Some(_) => Some(false),
            None => match self.script_attr(el, atom!("language")) {
                Some(l) if !l.is_empty() => is_js_type(&format!("text/{l}")).then_some(false),
                _ => Some(false),
            },
        }
    }

    pub(crate) fn child_text(&self, el: NodeId) -> DomString {
        let mut b = Vec::new();
        for c in self.dom.children(el).filter(|&c| self.dom.kind(c) == NodeKind::Text) {
            self.dom.text(c).expect("a text node").write_wtf8(&mut b);
        }
        DomString::from_wtf8(&b)
    }

    /// The standard's "prepare the script element"; `parser` when the
    /// parser reached the element's end tag.
    pub(crate) fn prepare_script(&mut self, e: &mut E, el: NodeId, parser: bool) {
        let mut f = self.scripts.flags(el);
        if f.started {
            return;
        }
        let parser_made = parser || f.parser;
        let has_async = self.dom.attribute(el, atom!("async")).is_some();
        f.parser = false;
        if parser_made && !has_async {
            f.force_async = true;
        }
        let source = self.child_text(el);
        let src = self.script_attr(el, atom!("src"));
        // scripts of other documents, child navigables' too, do not run yet
        let ours = self.dom.owner_document(el) == self.dom.document();
        let ty = self.script_type(el);
        let runs = (src.is_some() || !source.is_empty()) && ours && self.dom.is_connected(el) && ty.is_some();
        if runs {
            if parser_made {
                (f.parser, f.force_async) = (true, false);
            }
            f.started = true;
        }
        self.scripts.flags.insert(el.index(), f);
        if !runs || ty == Some(false) && self.dom.attribute(el, atom!("nomodule")).is_some() {
            return;
        }
        if ty == Some(true) {
            return self.prepare_module(e, el, src, parser_made, f.force_async);
        }
        let Some(src) = src else {
            let url = DomString::from_wtf8(b"inline");
            return self.execute_script(e, el, Some(source), &url, false);
        };
        let wait = match self.dom.attribute(el, atom!("defer")).is_some() {
            _ if has_async => Wait::Soon,
            true if parser_made => Wait::Defer,
            _ if parser_made => Wait::Blocking,
            _ if !f.force_async => Wait::InOrder,
            _ => Wait::Soon,
        };
        let url = DomString::from_wtf8(src.as_bytes());
        // an empty src fails without a fetch, as a task
        let fetch = if src.is_empty() { Fetch::Fail } else { Fetch::Classic };
        self.add_pending(e, el, url, if src.is_empty() { Wait::Soon } else { wait }, fetch);
    }

    /// Add a pending script; its id.
    pub(crate) fn add_pending(&mut self, e: &mut E, el: NodeId, url: DomString, wait: Wait, fetch: Fetch) -> u64 {
        let id = self.scripts.next_id;
        self.scripts.next_id += 1;
        let wrapper = (E::PLACES_WRAPPERS && self.dom.wrapper(el) != 0).then(|| Root::new(self.wrap(e, el)));
        let held = self.dom.hold(el);
        let s = &mut self.scripts;
        match wait {
            Wait::Blocking => s.blocking = Some(id),
            Wait::Defer => s.defer.push_back(id),
            Wait::InOrder => s.in_order.push_back(id),
            Wait::Soon => s.soon += 1,
        }
        let module = if let Fetch::Module(m, external) = fetch { Some((m, external)) } else { None };
        s.pending.insert(id, Pending { el: held, wrapper, url: url.clone(), wait, result: None, module });
        match fetch {
            Fetch::Fail => self.script_fetched(id, None),
            Fetch::Module(..) => {}
            Fetch::Classic => self.fetch_classic(id, url),
        }
        id
    }

    fn fetch_classic(&mut self, id: u64, url: DomString) {
        match self.scripts.loader.as_mut() {
            Some(l) => {
                // read as UTF-8, whatever the charset or the document's encoding
                let got = l(&text(&url)).map(|b| DomString::from_wtf8(String::from_utf8_lossy(&b).as_bytes()));
                self.script_fetched(id, got);
            }
            None => self.scripts.requests.push((id, url)),
        }
    }
}
