//! The `load` and `error` events of `<link rel=stylesheet>` elements:
//! the embedder fetches a stylesheet script linked and says when it came
//! (`sheet_loaded`); each link in the document with that `href`, as
//! written, then gets `load`, or `error` when the fetch failed, as a
//! loader waiting on its links expects. A link in the document's own
//! markup, whose sheet was fetched before its script ran on, gets none.
//! The embedder also says which sheets' responses were opaque, fetched
//! no-cors from another origin: their rules are not script's to read.

use std::collections::HashSet;

use madcawl_dom::NodeKind;
use madcawl_html::Namespace;
use madcawl_js::Engine;
use madcawl_str::atom;

use crate::event::Target;
use crate::host::DomHost;

impl<E: Engine> DomHost<E> {
    /// The linked stylesheets, by `href` as written, whose response was
    /// opaque, from now on; one that turns opaque or stops being so gets
    /// a new sheet when script next reads it.
    pub fn set_opaque_sheets(&mut self, opaque: HashSet<String>) {
        let state = &mut self.css.cssom;
        let (versions, last) = &mut state.links;
        for href in opaque.symmetric_difference(&state.opaque) {
            if let Some(v) = versions.get_mut(href) {
                *last += 1;
                *v = *last;
            }
        }
        state.opaque = opaque;
    }

    /// The stylesheet linked as `href` came (`ok`) or failed: fire `load`
    /// or `error` at the links that name it; how many there were.
    pub fn sheet_loaded(&mut self, e: &mut E, href: &str, ok: bool) -> usize {
        let dom = &self.dom;
        let links: Vec<_> = dom
            .descendants(dom.document())
            .filter(|&n| dom.kind(n) == NodeKind::Element && dom.local_name(n) == Some(atom!("link")) && dom.namespace(n) == Some(Namespace::Html))
            .filter(|&n| dom.attribute(n, atom!("href")).is_some_and(|v| crate::scripts::text(v) == href))
            .filter(|&n| {
                let rel = dom.attribute(n, atom!("rel")).map(crate::scripts::text).unwrap_or_default();
                rel.split(|c: char| c.is_ascii_whitespace()).any(|w| w.eq_ignore_ascii_case("stylesheet"))
            })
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
        links.len()
    }
}
