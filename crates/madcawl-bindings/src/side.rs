//! Host objects that are not nodes: events, collections and the like. Each is a box that
//! starts with the engine's 8-byte object header and a wrapper word, as
//! a node slot does, so the engine treats it as it treats a node: the
//! wrapper holds it by a count, and the collector asks for its edges.
//! The nodes it points at it holds through counted handles, which it
//! reports.

use std::collections::HashMap;

use madcawl_js::{ClassDef, Engine, HostRef, Owned, Tree};
use madcawl_str::abi;

use crate::event::{EventState, Held};
use crate::host::DomHost;

/// A side object, by its address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SideRef(usize);

#[repr(C)]
pub(crate) struct Side {
    header: u64,
    /// As a node's: the wrapper's pointer, with the preserved bit.
    pub wrapper: u64,
    pub data: SideData,
}

impl Side {
    pub(crate) fn count(&self) -> u32 { abi::refcount(self.header) }
}

pub(crate) enum SideData {
    Event(EventState),
    /// An `EventTarget` script made: its listeners are in the host's `side_listeners`.
    Target,
    DomException(crate::impls::dom_exception::DomException),
    /// A `NodeList` or `HTMLCollection` (`lists.rs`).
    List(crate::lists::ListState),
    /// An `AbortSignal` (`abort.rs`).
    Signal(crate::abort::SignalState),
    /// An `AbortController`: its signal, by a count.
    Controller(Held),
    /// An `Attr` (`attr.rs`).
    Attr(crate::attr::AttrState),
    /// An element's `attributes`: the element, by a count.
    AttrMap(Held),
    /// An element's `classList` and `dataset`: the element, by a count.
    TokenList(Held),
    StringMap(Held),
    /// An element's `style` (`style_attr.rs`) and a computed style (`computed_style.rs`).
    Style(Box<crate::style_attr::StyleState>),
    Computed(Box<crate::computed_style::ComputedState>),
    /// A `MediaQueryList` (`media.rs`).
    MediaList(Box<crate::media::MediaState>),
    /// The window's `Location`, `History`, `Crypto`, `Performance` and `Navigator`: what they read is the host's (`nav.rs`).
    Location,
    History,
    Crypto,
    Performance,
    Navigator,
    /// A Headers, Request or Response (`fetch_body.rs`); a mark or measure (`user_timing.rs`).
    Fetch(Box<crate::fetch_body::FetchData>),
    Entry(Box<crate::user_timing::EntryState>),
    /// A `PerformanceObserver`: the kind its first `observe` gave it; its callback is in the host's `details`.
    Observer(Option<crate::impls::performance_observer::Kind>),
    TextDecoder(Box<crate::impls::text_decoder::DecoderState>),
    TextEncoder,
    /// A `URL`: its `searchParams`, once read, by a count.
    Url(Box<crate::impls::url::UrlState>),
    /// A `URLSearchParams`: a URL's holds it, by a count.
    SearchParams(Box<crate::impls::url_search_params::Params>),
    Blob(crate::impls::blob::BlobData),
    Xhr(Box<crate::xhr::XhrState>),
    /// A Worker object: its worker's id (`workers.rs`), alive or not.
    Worker(u64),
    /// The objects of the Streams Standard (`streams.rs`): a controller
    /// names its stream, a reader or writer its stream while it has one.
    Readable(Box<crate::readable::ReadableState>),
    ReadableController(SideRef),
    ReadableReader(Option<SideRef>),
    Writable(Box<crate::writable::WritableState>),
    WritableController(SideRef),
    WritableWriter(Option<SideRef>),
}

impl SideData {
    /// The targets it holds by count, for `traverse`.
    pub(crate) fn held(&self, f: &mut impl FnMut(&Held)) {
        match self {
            SideData::Event(ev) => ev.held(f),
            SideData::List(l) => l.held(f),
            SideData::Controller(s) | SideData::AttrMap(s) | SideData::TokenList(s) | SideData::StringMap(s) => f(s),
            SideData::Style(s) => f(&s.owner),
            SideData::Computed(c) => f(&c.owner),
            SideData::Attr(a) => a.owner.iter().for_each(f),
            SideData::Url(u) => u.params.iter().for_each(f),
            SideData::SearchParams(p) => p.url.iter().for_each(f),
            _ => {}
        }
    }

    pub(crate) fn release(&mut self, out: &mut Vec<Held>) {
        match self {
            SideData::Event(ev) => ev.release(out),
            SideData::List(l) => l.release(out),
            // given back once: the object is freed or unlinked after this
            SideData::Controller(s) | SideData::AttrMap(s) | SideData::TokenList(s) | SideData::StringMap(s) => out.push(std::mem::replace(s, Held::Window(0))),
            SideData::Style(s) => out.push(std::mem::replace(&mut s.owner, Held::Window(0))),
            SideData::Computed(c) => out.push(std::mem::replace(&mut c.owner, Held::Window(0))),
            SideData::Attr(a) => out.extend(a.owner.take()),
            SideData::Url(u) => out.extend(u.params.take()),
            SideData::SearchParams(p) => out.extend(p.url.take()),
            _ => {}
        }
    }

    /// The class of a side object.
    pub(crate) fn class<E: Engine>(&self) -> &'static ClassDef<E, DomHost<E>> {
        use crate::generated as g;
        match self {
            SideData::Event(ev) => ev.class::<E>(),
            SideData::Target => &g::EventTargetClass::<E>::DEF,
            SideData::DomException(_) => &g::DOMExceptionClass::<E>::DEF,
            SideData::List(l) if l.is_node_list() => &g::NodeListClass::<E>::DEF,
            SideData::List(_) => &g::HTMLCollectionClass::<E>::DEF,
            SideData::Signal(_) => &g::AbortSignalClass::<E>::DEF,
            SideData::Controller(_) => &g::AbortControllerClass::<E>::DEF,
            SideData::Attr(_) => &g::AttrClass::<E>::DEF,
            SideData::AttrMap(_) => &g::NamedNodeMapClass::<E>::DEF,
            SideData::TokenList(_) => &g::DOMTokenListClass::<E>::DEF,
            SideData::StringMap(_) => &g::DOMStringMapClass::<E>::DEF,
            SideData::Style(_) | SideData::Computed(_) => &g::CSSStyleDeclarationClass::<E>::DEF,
            SideData::MediaList(_) => &g::MediaQueryListClass::<E>::DEF,
            SideData::Location => &g::LocationClass::<E>::DEF,
            SideData::History => &g::HistoryClass::<E>::DEF,
            SideData::Crypto => &g::CryptoClass::<E>::DEF,
            SideData::Performance => &g::PerformanceClass::<E>::DEF,
            SideData::Navigator => &g::NavigatorClass::<E>::DEF,
            SideData::Entry(s) => s.class::<E>(),
            SideData::Fetch(f) => f.class::<E>(),
            SideData::Observer(_) => &g::PerformanceObserverClass::<E>::DEF,
            SideData::TextDecoder(_) => &g::TextDecoderClass::<E>::DEF,
            SideData::TextEncoder => &g::TextEncoderClass::<E>::DEF,
            SideData::Url(_) => &g::URLClass::<E>::DEF,
            SideData::SearchParams(_) => &g::URLSearchParamsClass::<E>::DEF,
            SideData::Blob(_) => &g::BlobClass::<E>::DEF,
            SideData::Xhr(_) => &g::XMLHttpRequestClass::<E>::DEF,
            SideData::Worker(_) => &g::WorkerClass::<E>::DEF,
            SideData::Readable(_) => &g::ReadableStreamClass::<E>::DEF,
            SideData::ReadableController(_) => &g::ReadableStreamDefaultControllerClass::<E>::DEF,
            SideData::ReadableReader(_) => &g::ReadableStreamDefaultReaderClass::<E>::DEF,
            SideData::Writable(_) => &g::WritableStreamClass::<E>::DEF,
            SideData::WritableController(_) => &g::WritableStreamDefaultControllerClass::<E>::DEF,
            SideData::WritableWriter(_) => &g::WritableStreamDefaultWriterClass::<E>::DEF,
        }
    }
}

#[derive(Default)]
pub(crate) struct Sides {
    pub(crate) map: HashMap<usize, Box<Side>>,
    /// Whose count reached 0, freed when the host settles.
    pub(crate) zero: Vec<usize>,
    /// Whose count dropped and stayed above 0: cycle candidates.
    pub(crate) suspects: Vec<usize>,
}

impl Sides {
    /// A new side object, with no count: freed at the next settle unless
    /// something holds it by then.
    pub fn add(&mut self, data: SideData) -> SideRef {
        let b = Box::new(Side { header: abi::with_refcount(abi::header(0, 0), 0), wrapper: 0, data });
        let addr = std::ptr::from_ref::<Side>(&b) as usize;
        self.map.insert(addr, b);
        self.zero.push(addr);
        SideRef(addr)
    }

    pub fn get(&self, r: SideRef) -> &Side {
        self.map.get(&r.0).expect("a live side object")
    }

    pub fn get_mut(&mut self, r: SideRef) -> &mut Side {
        self.map.get_mut(&r.0).expect("a live side object")
    }

    pub fn len(&self) -> usize { self.map.len() }

    pub fn of(&self, obj: HostRef) -> Option<SideRef> {
        self.map.contains_key(&obj.addr()).then_some(SideRef(obj.addr()))
    }

    pub fn inc(&mut self, r: SideRef) {
        let s = self.get_mut(r);
        s.header = abi::with_refcount(s.header, abi::refcount(s.header) + 1);
    }

    pub fn dec(&mut self, r: SideRef) {
        let s = self.get_mut(r);
        let n = abi::refcount(s.header) - 1;
        s.header = abi::with_refcount(s.header, n);
        if n == 0 { self.zero.push(r.0) } else { self.suspects.push(r.0) }
    }
}

impl SideRef {
    /// No side object: a place a real one fills before it is read.
    pub(crate) const NONE: SideRef = SideRef(0);

    pub(crate) fn at(addr: usize) -> SideRef {
        SideRef(addr)
    }

    pub(crate) fn host_ref(self) -> HostRef {
        HostRef::new(self.0).expect("a box is never at 0")
    }
}

impl<E: Engine> DomHost<E> {
    /// The wrapper of side object `r`, made if it has none or the one it
    /// has is dead, with a count for the caller.
    pub(crate) fn wrap_side(&mut self, e: &mut E, r: SideRef) -> Owned<E::Value> {
        self.wrap_side_in(e, r, self.realm)
    }

    /// [`DomHost::wrap_side`], a wrapper it has to make made in `realm`.
    pub(crate) fn wrap_side_in(&mut self, e: &mut E, r: SideRef, realm: E::Realm) -> Owned<E::Value> {
        let w = self.sides.get(r).wrapper;
        if w != 0 {
            if let Some(v) = e.wrapper_upgrade(w & !1) {
                return v;
            }
            self.side_wrapper_gone(e, r);
        }
        let obj = r.host_ref();
        let v = e.new_wrapper(realm, self.sides.get(r).data.class::<E>(), obj);
        let word = E::wrapper_word(v.get());
        self.sides.get_mut(r).wrapper = word;
        self.sides.inc(r);
        if E::PLACES_WRAPPERS {
            if !self.place_side(e, r) {
                self.unplaced_sides.push(r);
            }
            self.keep_target(e, r, v.get());
            self.keep_child_list(e, r, v.get());
            self.keep_owned(e, r, v.get());
        }
        v
    }

    /// The wrapper of side object `r` with a count, when `r` is still a
    /// side object and its wrapper lives; one found dead is let go of.
    pub(crate) fn live_side_wrapper(&mut self, e: &mut E, r: SideRef) -> Option<Owned<E::Value>> {
        let w = self.sides.of(r.host_ref()).map_or(0, |r| self.sides.get(r).wrapper);
        if w == 0 {
            return None;
        }
        let v = e.wrapper_upgrade(w & !1);
        if v.is_none() {
            self.side_wrapper_gone(e, r);
        }
        v
    }

    /// Place the wrapper of `r` in no tree: it lives while script holds
    /// it. `false` when the engine could not place it now.
    fn place_side(&mut self, e: &mut E, r: SideRef) -> bool {
        let word = self.sides.get(r).wrapper & !1;
        let mut refused = Vec::new();
        if !e.place_wrappers(Tree::New, &[word], &mut refused) {
            return false;
        }
        if !refused.is_empty() {
            self.side_wrapper_gone(e, r);
        }
        true
    }

    /// Place the side wrappers the engine could not place before.
    pub(crate) fn place_sides(&mut self, e: &mut E) {
        for r in std::mem::take(&mut self.unplaced_sides) {
            let live = self.sides.map.get(&r.0).is_some_and(|s| s.wrapper != 0);
            if live && !self.place_side(e, r) {
                self.unplaced_sides.push(r);
            }
        }
    }

    /// The wrapper of `r` is gone or refused: clear its word and its count.
    fn side_wrapper_gone(&mut self, e: &mut E, r: SideRef) {
        self.drop_side_members(r);
        let w = std::mem::take(&mut self.sides.get_mut(r).wrapper);
        if w & 1 != 0 {
            // SAFETY: the count the preserved edge held
            e.release(unsafe { Owned::from_raw(E::wrapper_value(w & !1)) });
        }
        self.sides.dec(r);
    }
}
