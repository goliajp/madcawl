//! The stylesheets a loaded document's script links: once a turn of its
//! script changed the tree, a `<link rel=stylesheet>` whose sheet the
//! page does not hold yet is fetched on the page's connection, as one in
//! the document's own markup was, at most `MAX_LATE_SHEETS` of them a
//! document, each once, in the mode its `crossorigin` asks for
//! (`sheet_fetch.rs`). A sheet that arrives styles the page, and the
//! computed styles its script reads, from then on; then its links get
//! `load`, or `error` when the fetch failed. Each `href` is fetched once
//! for each CORS mode it is linked in; a `data:` one is decoded in place
//! of a fetch, and one past the cap, or of a scheme not fetched, fails
//! at once. The markup's failed ones are kept, as many as it asked for
//! at most, and `MAX_LATE_FAILED` of script's; a link to another that
//! fails gets no event. A link
//! connected after its sheet came or failed gets its event from the
//! page's script itself.

use std::collections::HashMap;

use madcawl_css::style::{LinkKey, SheetSource, sheet_sources};
use madcawl_net::Url;

use super::loader::Pending;
use super::page::Page;
use super::sheet_fetch::{SheetAt, opaque, sheet_at, sheet_request};

/// The most stylesheets a document's script links that are fetched.
pub const MAX_LATE_SHEETS: usize = 64;

/// The most failed stylesheets a document keeps, so each fails once.
pub const MAX_LATE_FAILED: usize = 64;

/// What a document asked for of the stylesheets its script linked.
#[derive(Default)]
pub(crate) struct LateSheets {
    /// `href` as written and CORS mode, to the request while it is in
    /// flight
    asked: HashMap<LinkKey, Option<u64>>,
    /// How many were fetched or decoded, and how many failed
    count: usize,
    failed: usize,
    /// The tree version last looked at
    seen: Option<u64>,
}

impl LateSheets {
    /// Those of the markup that failed, bounded by what the markup asks
    /// for: script linking them again does not ask again.
    pub(crate) fn settled(&mut self, failed: Vec<LinkKey>) {
        self.asked.extend(failed.into_iter().map(|k| (k, None)));
    }
}

impl Page {
    /// Takes in the late stylesheets that arrived, and asks for those a
    /// changed tree links.
    pub(crate) fn late_sheets(&mut self) -> std::io::Result<()> {
        let (Some(s), Some(conn)) = (self.loader.live.as_mut(), self.conn.as_mut()) else { return Ok(()) };
        let (doc, inflight) = (&mut self.doc, &mut self.loader.inflight);
        let mut done = Vec::new();
        for (key, at) in doc.late.asked.iter_mut() {
            let Some(i) = at.and_then(|id| inflight.iter().position(|(x, p)| *x == id && p.is_done())) else { continue };
            let (_, p) = inflight.remove(i);
            *at = None;
            let ok = p.failed.is_none() && p.status.is_some_and(|s| s < 400);
            if ok {
                let opaque = opaque(&p, &s.url);
                match opaque {
                    true => doc.opaque.insert(key.clone()),
                    false => doc.opaque.remove(key),
                };
                s.page.sheet_came(key, &p.body, opaque);
                doc.sheets.insert(key.clone(), p.body);
            }
            done.push((key.clone(), ok));
        }
        if !done.is_empty() {
            s.page.sheets_loaded(&done);
            doc.mark_stale();
        }
        let v = doc.dom.tree_version();
        if doc.late.seen == Some(v) {
            return Ok(());
        }
        doc.late.seen = Some(v);
        let Ok(base) = Url::parse(&s.url) else { return Ok(()) };
        let mut settled = Vec::new();
        for src in sheet_sources(&doc.dom) {
            let SheetSource::Link { key, .. } = src else { continue };
            // an empty `href` names no sheet to fetch
            if key.href.is_empty() || doc.sheets.contains_key(&key) || doc.late.asked.contains_key(&key) {
                continue;
            }
            let at = if doc.late.count == MAX_LATE_SHEETS { SheetAt::Fails } else { sheet_at(&base, &key.href) };
            match at {
                SheetAt::Net(u) => {
                    let id = conn.fetch(sheet_request(key.cors, u.as_str(), base.as_str()))?;
                    inflight.push((id, Pending::new("stylesheet", "GET", u.as_str().to_owned())));
                    doc.late.asked.insert(key, Some(id));
                    doc.late.count += 1;
                }
                SheetAt::Data(body) => {
                    doc.opaque.remove(&key);
                    s.page.sheet_came(&key, &body, false);
                    doc.sheets.insert(key.clone(), body);
                    doc.late.count += 1;
                    settled.push((key, true));
                }
                SheetAt::Fails if doc.late.failed < MAX_LATE_FAILED => {
                    doc.late.asked.insert(key.clone(), None);
                    doc.late.failed += 1;
                    settled.push((key, false));
                }
                SheetAt::Fails => {}
            }
        }
        if !settled.is_empty() {
            s.page.sheets_loaded(&settled);
            doc.mark_stale();
        }
        Ok(())
    }
}
