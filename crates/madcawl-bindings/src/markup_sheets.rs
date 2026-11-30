//! The stylesheets of a document's own markup, for an embedder that
//! fetches them while the document loads (`fetch_markup_sheets`): each
//! `<link rel=stylesheet>` the parser inserts asks for its sheet at
//! once, by its `href` as written and the CORS mode its `crossorigin`
//! asks for (`take_sheet_requests`), and delays the window's `load`
//! until the embedder says the sheet came or failed (`sheet_loaded`), as
//! HTML's link fetch delays the load event. A link whose `href` and mode
//! were asked for already shares that request, or, when that sheet came
//! or failed already, gets its `load` or `error` in a task of its own
//! (`link_load.rs`). Without the embedder's word no request is made and
//! nothing waits.
//!
//! Not done: a pending sheet does not block a classic script after it.

use std::collections::HashSet;

use madcawl_css::style::{LinkKey, SheetOwner, sheet_owner};
use madcawl_dom::NodeId;
use madcawl_js::Engine;

use crate::host::DomHost;

/// The most stylesheets a document's markup asks for; a link to
/// another is neither fetched nor waited for, and gets no event.
const MAX_MARKUP_SHEETS: usize = 128;

#[derive(Default)]
pub(crate) struct MarkupSheets {
    on: bool,
    /// Asked for, not taken by the embedder yet
    requests: Vec<LinkKey>,
    /// Asked for and not come yet: each delays the window's `load`
    pub pending: HashSet<LinkKey>,
    /// Every one asked for, so each is asked once; at most
    /// `MAX_MARKUP_SHEETS`
    asked: HashSet<LinkKey>,
    /// Every one the embedder said came or failed, markup's or script's,
    /// and how many of them failed (`link_load.rs`)
    pub settled: HashSet<LinkKey>,
    pub settled_failed: usize,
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
    /// stylesheet not asked for yet ask for it; the others get their
    /// event once their sheet has come or failed.
    pub(crate) fn links_parsed(&mut self, links: &[NodeId]) {
        let mut met = Vec::new();
        for &n in links {
            if self.css.markup.on
                && self.dom.in_main_tree(n)
                && let Some(SheetOwner::Link(key)) = sheet_owner(&self.dom, n)
                // an empty `href` names no sheet to fetch
                && !key.href.is_empty()
                && !self.css.markup.asked.contains(&key)
                && self.css.markup.asked.len() < MAX_MARKUP_SHEETS
            {
                let m = &mut self.css.markup;
                m.asked.insert(key.clone());
                m.pending.insert(key.clone());
                m.requests.push(key);
            } else {
                met.push(n);
            }
        }
        self.links_connected(&met);
    }
}
