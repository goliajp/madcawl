//! The stylesheets of a document's own markup, for an embedder that
//! fetches them while the document loads (`fetch_markup_sheets`): each
//! `<link rel=stylesheet>` the parser inserts asks for its sheet at
//! once, by its `href` as written and the CORS mode its `crossorigin`
//! asks for (`take_sheet_requests`), and delays the window's `load`
//! until the embedder says the sheet came or failed (`sheet_loaded`), as
//! HTML's link fetch delays the load event. A link whose `href` and mode
//! were asked for already shares that request. Without the embedder's
//! word no request is made and nothing waits.
//!
//! Not done: a pending sheet does not block a classic script after it.

use std::collections::HashSet;

use madcawl_css::style::{LinkKey, SheetOwner, sheet_owner};
use madcawl_dom::NodeId;
use madcawl_js::Engine;

use crate::host::DomHost;

#[derive(Default)]
pub(crate) struct MarkupSheets {
    on: bool,
    /// Asked for, not taken by the embedder yet
    requests: Vec<LinkKey>,
    /// Asked for and not come yet: each delays the window's `load`
    pub pending: HashSet<LinkKey>,
    /// Every one asked for, so each is asked once
    asked: HashSet<LinkKey>,
}

impl MarkupSheets {
    pub(crate) fn delays_load(&self) -> bool {
        !self.pending.is_empty()
    }

    pub(crate) fn has_requests(&self) -> bool {
        !self.requests.is_empty()
    }
}

impl<E: Engine> DomHost<E> {
    /// The embedder fetches the stylesheets the parser meets from now on
    /// and says when each came: set before the document is parsed.
    pub fn fetch_markup_sheets(&mut self) {
        self.css.markup.on = true;
    }

    /// The stylesheets the parser met since the last call.
    pub fn take_sheet_requests(&mut self) -> Vec<LinkKey> {
        std::mem::take(&mut self.css.markup.requests)
    }

    /// The parser inserted `links`: those in the document that name a
    /// stylesheet ask for it.
    pub(crate) fn links_parsed(&mut self, links: &[NodeId]) {
        if !self.css.markup.on {
            return;
        }
        for &n in links {
            if !self.dom.in_main_tree(n) {
                continue;
            }
            let Some(SheetOwner::Link(key)) = sheet_owner(&self.dom, n) else { continue };
            // an empty `href` names no sheet to fetch
            if key.href.is_empty() {
                continue;
            }
            let m = &mut self.css.markup;
            if m.asked.insert(key.clone()) {
                m.pending.insert(key.clone());
                m.requests.push(key);
            }
        }
    }
}
