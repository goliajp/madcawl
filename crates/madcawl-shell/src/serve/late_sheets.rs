//! The stylesheets a loaded document's script links: once a turn of its
//! script changed the tree, a `<link rel=stylesheet>` whose sheet the
//! page does not hold yet is fetched on the page's connection, as one in
//! the document's own markup was, at most `MAX_LATE_SHEETS` of them a
//! document, each once, in the mode its `crossorigin` asks for
//! (`sheet_fetch.rs`). A sheet that arrives styles the page, and the
//! computed styles its script reads, from then on; then its links get
//! `load`, or `error` when the fetch failed.

use std::collections::HashMap;

use madcawl_css::style::{SheetSource, sheet_sources};
use madcawl_net::Url;

use super::loader::Pending;
use super::page::Page;
use super::sheet_fetch::{opaque, sheet_request};

/// The most stylesheets a document's script links that are fetched.
pub const MAX_LATE_SHEETS: usize = 64;

/// What a document asked for of the stylesheets its script linked.
#[derive(Default)]
pub(crate) struct LateSheets {
    /// `href` as written, to the request while it is in flight
    asked: HashMap<String, Option<u64>>,
    /// The tree version last looked at
    seen: Option<u64>,
}

impl Page {
    /// Takes in the late stylesheets that arrived, and asks for those a
    /// changed tree links.
    pub(crate) fn late_sheets(&mut self) -> std::io::Result<()> {
        let (Some(s), Some(conn)) = (self.loader.live.as_mut(), self.conn.as_mut()) else { return Ok(()) };
        let (doc, inflight) = (&mut self.doc, &mut self.loader.inflight);
        let mut done = Vec::new();
        for (href, at) in doc.late.asked.iter_mut() {
            let Some(i) = at.and_then(|id| inflight.iter().position(|(x, p)| *x == id && p.is_done())) else { continue };
            let (_, p) = inflight.remove(i);
            *at = None;
            let ok = p.failed.is_none() && p.status.is_some_and(|s| s < 400);
            if ok {
                match opaque(&p, &s.url) {
                    true => doc.opaque.insert(href.clone()),
                    false => doc.opaque.remove(href),
                };
                doc.sheets.insert(href.clone(), p.body);
            }
            done.push((href.clone(), ok));
        }
        if !done.is_empty() {
            s.page.linked_sheets(&doc.sheets, &doc.opaque);
            s.page.sheets_loaded(&done);
            doc.mark_stale();
        }
        let v = doc.dom.tree_version();
        if doc.late.seen == Some(v) {
            return Ok(());
        }
        doc.late.seen = Some(v);
        let Ok(base) = Url::parse(&s.url) else { return Ok(()) };
        for src in sheet_sources(&doc.dom) {
            let SheetSource::Link { href, node, .. } = src else { continue };
            if doc.late.asked.len() == MAX_LATE_SHEETS || doc.sheets.contains_key(&href) || doc.late.asked.contains_key(&href) {
                continue;
            }
            let Some(u) = base.join(href.trim()).ok().filter(|u| matches!(u.scheme(), "http" | "https")) else { continue };
            let id = conn.fetch(sheet_request(&doc.dom, node, u.as_str(), base.as_str()))?;
            inflight.push((id, Pending::new("stylesheet", "GET", u.as_str().to_owned())));
            doc.late.asked.insert(href, Some(id));
        }
        Ok(())
    }
}
