//! `window.getComputedStyle(element, pseudoElt)` of CSSOM: a new read-only
//! CSSStyleDeclaration over the element's computed values, or those of
//! one of its pseudo-elements, read when a property is read. They are
//! computed values, not CSSOM's resolved values: where a browser would
//! give the used value from layout (`width`, `height`, `margin`, `top`
//! and the like in px), this gives the computed one (`auto`, a
//! percentage). A shorthand reads as the serialization of its
//! longhands' values, when it has one. The values come from the cascade
//! run over the document's stylesheets (its `<style>` elements, and the
//! linked ones the embedder handed over) for the viewport media queries
//! see. Nothing runs until script reads one; the styles are kept, and
//! after attribute changes only what they reach is styled again
//! (`Cascade::restyle`), from the record the DOM keeps of them; the
//! cascade runs in full after any other change to the document, and
//! when the linked stylesheets or the viewport changed. An element
//! outside the document has no computed values: every property reads as
//! the empty string.

use std::collections::HashMap;
use std::sync::OnceLock;

use madcawl_css::style::{
    Change, Declarations, Device, ElementStates, Fetched, KeptCascade, LinkKey, LinkedSheets, Prop, Scope, SheetCache, Styles, canonical,
    document_sheets_cached_except, shorthand_longhands,
};
use madcawl_dom::{Dom, NodeId, StyleChange};
use madcawl_html::Encoding;
use madcawl_js::{Ctx, Engine, ErrorKind, Owned};
use madcawl_str::{DomString, atom};

use crate::convert::{Any, Thrown, arg, need, node, plain, run, throw, throw_dom};
use crate::event::{Held, Target};
use crate::generated::ElementClass;
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

/// What the parsed stylesheets of computed styles may weigh, as the
/// sheet cache estimates it; a sheet over a quarter of it is parsed
/// again on each run
pub(crate) const SHEET_WEIGHT: usize = 32 << 20;

/// The most attribute changes the DOM records between two reads; past
/// it the next read runs the cascade in full.
const MAX_STYLE_CHANGES: usize = 1024;

/// Which box a computed style reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Element,
    /// `::after` when true, `::before` when false
    Generated(bool),
    /// another pseudo-element, which has no box of its own here
    Other,
}

pub(crate) struct ComputedState {
    /// The element, by a count
    pub owner: Held,
    of: Of,
}

/// What CSSStyleDeclaration keeps in the host.
#[derive(Default)]
pub(crate) struct CssState {
    /// The property attributes are defined (`css_props.rs`)
    pub properties: bool,
    /// The linked stylesheets' bytes by `href` as written and CORS
    /// mode, and a count of the times they or the sheets script disabled
    /// changed
    pub linked: (HashMap<LinkKey, Vec<u8>>, u64),
    pub(crate) kept: Option<Kept>,
    pub sheets: Option<SheetCache>,
    states: Option<ElementStates>,
    /// CSSOM's style sheets (`sheets.rs`)
    pub cssom: crate::sheets::SheetsState,
    pub markup: crate::markup_sheets::MarkupSheets,
}

/// The document's styles, the cascade that made them, and the linked
/// stylesheets' count and viewport it ran for.
pub(crate) struct Kept {
    cascade: KeptCascade,
    pub(crate) styles: Styles,
    linked: u64,
    device: Device,
}

/// The supported longhands, by name in alphabetical order: a computed
/// declaration's items.
fn longhands() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut v: Vec<&str> = Prop::ALL.iter().map(|p| p.name()).collect();
        v.sort_unstable();
        v
    })
}

impl<E: Engine> DomHost<E> {
    /// The bytes of the document's linked stylesheets, by `href` as
    /// written and CORS mode, for computed styles from now on.
    pub fn set_linked_sheets(&mut self, sheets: HashMap<LinkKey, Vec<u8>>) {
        self.note_handed_over(&sheets);
        let n = self.css.linked.1 + 1;
        self.css.linked = (sheets, n);
    }

    fn computed_state(&self, r: SideRef) -> Option<&ComputedState> {
        match &self.sides.get(r).data {
            SideData::Computed(c) => Some(c),
            _ => None,
        }
    }

    pub(crate) fn is_computed(&self, r: SideRef) -> bool {
        self.computed_state(r).is_some()
    }

    /// Throws NoModificationAllowedError when `r` is a computed style.
    pub(crate) fn writable(&mut self, e: &mut E, r: SideRef) -> Result<(), Thrown> {
        match self.is_computed(r) {
            true => Err(throw_dom(e, self, "NoModificationAllowedError", "a computed style is read-only")),
            false => Ok(()),
        }
    }

    /// The document's styles, brought up to date with the changes the
    /// DOM recorded since the last read.
    pub(crate) fn computed_styles(&mut self) -> &Styles {
        if !self.dom.tracks_style() {
            self.dom.track_style(MAX_STYLE_CHANGES);
        }
        let mut changes = Vec::new();
        let kept = self.dom.take_style_changes(&mut changes);
        let (linked, device) = (self.css.linked.1, self.media.device);
        // an attribute of a `<style>` or `<link>` may change the stylesheets
        let in_place = kept && !changes.iter().any(|c| is_sheet_element(&self.dom, c));
        let states = self.css.states.get_or_insert_with(ElementStates::new);
        match self.css.kept.as_mut() {
            Some(k) if in_place && (k.linked, k.device) == (linked, device) => {
                if !changes.is_empty() {
                    let css: Vec<Change> = changes.into_iter().map(css_change).collect();
                    k.cascade.restyle(&self.dom, &mut k.styles, states, &css);
                }
            }
            _ => {
                let off = self.disabled_sheet_nodes();
                let cache = self.css.sheets.get_or_insert_with(|| SheetCache::new(SHEET_WEIGHT));
                let scope = Scope { partition: 0, site: "" };
                let links = &mut Linked(&self.css.linked.0);
                let sheets = document_sheets_cached_except(&self.dom, device, Encoding::Utf8, links, cache, scope, &|n, alternate| alternate != off.contains(&n));
                let cascade = match self.css.kept.take() {
                    Some(k) if k.cascade.is_over(device, &sheets) => k.cascade,
                    _ => KeptCascade::new(device, sheets),
                };
                let styles = cascade.compute(&self.dom);
                self.css.kept = Some(Kept { cascade, styles, linked, device });
            }
        }
        &self.css.kept.as_ref().expect("styled just now").styles
    }

    /// Property `name` (a custom property's as given, any other's ASCII
    /// lowercase) of `r` when it is a computed style; `None` when it is
    /// not one.
    pub(crate) fn computed_value(&mut self, r: SideRef, name: &str) -> Option<DomString> {
        let c = self.computed_state(r)?;
        let (el, of) = (held_element(&c.owner), c.of);
        let mut out = String::new();
        if let Some(el) = el {
            write_value(self.computed_styles(), el, of, name, &mut out);
        }
        Some(DomString::from_wtf8(out.as_bytes()))
    }

    /// How many properties `r` has, when it is a computed style.
    pub(crate) fn computed_length(&self, r: SideRef) -> Option<u32> {
        self.computed_state(r).map(|_| longhands().len() as u32)
    }

    /// The name of property `i` of `r`, when it is a computed style.
    pub(crate) fn computed_item(&self, r: SideRef, i: u32) -> Option<Option<&'static str>> {
        self.computed_state(r).map(|_| longhands().get(i as usize).copied())
    }
}

pub(crate) struct Linked<'a>(pub &'a HashMap<LinkKey, Vec<u8>>);

impl LinkedSheets for Linked<'_> {
    fn identity(&mut self, _: &LinkKey) -> Option<Vec<u8>> {
        None
    }

    fn fetch(&mut self, link: &LinkKey) -> Option<Fetched<'_>> {
        Some(Fetched { bytes: self.0.get(link)?.as_slice().into(), identity: None })
    }
}

fn held_element(h: &Held) -> Option<NodeId> {
    match h {
        Held::Node(n) => Some(n.id()),
        _ => None,
    }
}

fn is_sheet_element(dom: &Dom, c: &StyleChange) -> bool {
    matches!(dom.local_name(c.el), Some(n) if n == atom!("style") || n == atom!("link"))
}

fn css_change(c: StyleChange) -> Change {
    let old = c.old.map(|v| {
        let mut b = Vec::new();
        v.write_wtf8(&mut b);
        String::from_utf8_lossy(&b).into_owned()
    });
    Change::Attribute { el: c.el, name: c.name, old }
}

fn write_value(styles: &Styles, el: NodeId, of: Of, name: &str, out: &mut String) {
    if name.starts_with("--") {
        out.push_str(styles.custom_property(el, name).unwrap_or(""));
        return;
    }
    let Some(name) = canonical(name) else { return };
    if let Some(longhands) = shorthand_longhands(name) {
        return write_shorthand(styles, el, of, name, &longhands, out);
    }
    let Some(p) = Prop::from_name(name) else { return };
    match of {
        Of::Element => styles.get(el).map(|s| s.write_css(p, out)),
        Of::Generated(after) => styles.pseudo_or_none(el, Some(after)).map(|s| s.write_css(p, out)),
        Of::Other => styles.pseudo_or_none(el, None).map(|s| s.write_css(p, out)),
    };
}

/// Shorthand `name` as a declaration block of its longhands' values
/// serializes it; nothing when one of them has no value here.
fn write_shorthand(styles: &Styles, el: NodeId, of: Of, name: &str, longhands: &[&str], out: &mut String) {
    let mut block = String::new();
    for l in longhands {
        block.push_str(l);
        block.push(':');
        let at = block.len();
        write_value(styles, el, of, l, &mut block);
        if block.len() == at {
            return;
        }
        block.push(';');
    }
    Declarations::parse(&block).value(name, out);
}

/// `pseudoElt` as CSSOM reads it: one not starting with a colon reads
/// the element; a pseudo-element selector names one, `::before` and
/// `::after` (and the legacy single-colon forms of those and of
/// `::first-line` and `::first-letter`) among them; anything else
/// starting with a colon is an error.
fn pseudo_of(v: &DomString) -> Option<Of> {
    let mut b = Vec::new();
    v.write_wtf8(&mut b);
    b.make_ascii_lowercase();
    Some(match b.as_slice() {
        b if !b.starts_with(b":") => Of::Element,
        b"::before" | b":before" => Of::Generated(false),
        b"::after" | b":after" => Of::Generated(true),
        b":first-line" | b":first-letter" => Of::Other,
        b => match b.strip_prefix(b"::")? {
            b"first-line" | b"first-letter" | b"marker" | b"placeholder" | b"selection" | b"backdrop" | b"file-selector-button"
            | b"grammar-error" | b"spelling-error" | b"target-text" | b"cue" | b"details-content" => Of::Other,
            _ => return None,
        },
    })
}

/// `getComputedStyle(elt, pseudoElt)` of window `w`: a new declaration
/// each call, null once its window is gone.
fn get_computed_style<E: Engine>(e: &mut E, h: &mut DomHost<E>, w: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    run(e, h, |e, h| {
        need(e, args, 1)?;
        let el = node(e, h, arg::<E>(args, 0), &ElementClass::<E>::DEF)?;
        let p = arg::<E>(args, 1);
        let of = match e.kind(p) {
            madcawl_js::ValueKind::Undefined | madcawl_js::ValueKind::Null => Of::Element,
            _ => pseudo_of(&crate::convert::dom_string(e, h, p)?).ok_or_else(|| throw(e, ErrorKind::Type, "not a pseudo-element"))?,
        };
        let Some(realm) = h.realm_of(w) else { return Ok(Any(plain::<E>(E::null()))) };
        h.define_css_properties(e);
        let owner = h.hold_target(Target::Node(el));
        let r = h.sides.add(SideData::Computed(Box::new(ComputedState { owner, of })));
        Ok(Any(h.wrap_side_in(e, r, realm)))
    })
}

// SAFETY: called as a host function made for E and DomHost<E>
pub(crate) unsafe extern "C" fn get_computed_style_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, get_computed_style::<E>) }
}
