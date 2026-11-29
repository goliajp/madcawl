//! The `load` and `error` events of `<link rel=stylesheet>` elements:
//! the embedder fetches a link's stylesheet, hands its bytes over
//! (`add_linked_sheet`) and says when it came or failed
//! (`sheet_loaded`); each link in the document with that `href`, as
//! written, and CORS mode then gets `load`, or `error` when the fetch
//! failed, as a loader waiting on its links expects. The embedder also
//! says which sheets' responses were opaque, fetched no-cors from
//! another origin: their rules are not script's to read.

use std::collections::HashSet;

use madcawl_css::style::{LinkKey, SheetOwner, sheet_owner};
use madcawl_js::Engine;
use madcawl_str::atom;

use crate::event::Target;
use crate::host::DomHost;

impl<E: Engine> DomHost<E> {
    /// The linked stylesheets whose response was opaque, from now on;
    /// one that turns opaque or stops being so gets a new sheet when
    /// script next reads it.
    pub fn set_opaque_sheets(&mut self, opaque: HashSet<LinkKey>) {
        let state = &mut self.css.cssom;
        let (versions, last) = &mut state.links;
        for key in opaque.symmetric_difference(&state.opaque) {
            if let Some(v) = versions.get_mut(key) {
                *last += 1;
                *v = *last;
            }
        }
        state.opaque = opaque;
    }

    /// The bytes of the stylesheet `key` names came, its response
    /// `opaque` or not: computed styles and the `sheet` of its links have
    /// them from now on, the others handed over kept.
    pub fn add_linked_sheet(&mut self, key: LinkKey, bytes: Vec<u8>, opaque: bool) {
        let state = &mut self.css.cssom;
        let changed = self.css.linked.0.get(&key) != Some(&bytes) || state.opaque.contains(&key) != opaque;
        if changed {
            state.links.1 += 1;
            state.links.0.insert(key.clone(), state.links.1);
        }
        match opaque {
            true => state.opaque.insert(key.clone()),
            false => state.opaque.remove(&key),
        };
        self.css.linked.0.insert(key, bytes);
        self.css.linked.1 += 1;
    }

    /// The stylesheet `key` names came (`ok`) or failed: fire `load` or
    /// `error` at the links that name it, then let the window's `load`
    /// go when it waited on the sheet; how many links there were.
    pub fn sheet_loaded(&mut self, e: &mut E, key: &LinkKey, ok: bool) -> usize {
        let dom = &self.dom;
        let links: Vec<_> = dom
            .descendants(dom.document())
            .filter(|&n| dom.local_name(n) == Some(atom!("link")))
            .filter(|&n| matches!(sheet_owner(dom, n), Some(SheetOwner::Link(k)) if k == *key))
            .collect();
        let ty = if ok { atom!("load") } else { atom!("error") };
        // held, so a listener that takes a later one out does not free it
        let held: Vec<_> = links.iter().map(|&n| self.hold_target(Target::Node(n))).collect();
        for &n in &links {
            self.fire_simple(e, Target::Node(n), ty, false);
        }
        for h in held {
            self.let_go_held(h);
        }
        if self.css.markup.pending.remove(key) {
            self.check_load();
        }
        links.len()
    }
}
