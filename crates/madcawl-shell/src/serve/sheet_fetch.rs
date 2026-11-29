//! A linked stylesheet's request, and whether script may read its
//! sheet's rules. The link's `crossorigin` attribute, a CORS settings
//! attribute, picks the request's mode and credentials mode as HTML's
//! "create a potential-CORS request" does: absent, no-cors with
//! credentials; `use-credentials`, cors with credentials; any other
//! value, as `anonymous`, cors with credentials only to the document's
//! origin. A cors response another origin did not allow is a network
//! error the network service gives as one, so the link gets no sheet.
//! A response is opaque, its rules not script's to read, when it was
//! fetched no-cors and a hop of it went to another origin than the
//! document's: Fetch taints it opaque from that hop on, a redirect back
//! included. A cors response is basic or cors, readable either way.

use madcawl_css::style::{SheetSource, sheet_sources};
use madcawl_dom::{Dom, NodeId};
use madcawl_net::Url;
use madcawl_net::wire::{Frame, kind, tag};
use madcawl_str::atom;

use super::doc::Parsed;
use super::loader::{Loader, MAX_SHEETS, Pending};
use super::net::NetConn;
use super::scripts::initiator;

/// The FETCH of the stylesheet `link` names, at `url`, of the document
/// at `doc`.
pub(super) fn sheet_request(dom: &Dom, link: NodeId, url: &str, doc: &str) -> Frame {
    let cors = dom.attribute(link, atom!("crossorigin"));
    let credentials = |v: &str| if v.eq_ignore_ascii_case("use-credentials") { 1 } else { 2 };
    // wire values: credentials 1 include, 2 same-origin; mode 0 no-cors, 1 cors
    let (credentials, mode) = cors.map_or((1, 0), |v| (v.as_ascii_str().map_or(2, credentials), 1));
    let f = Frame::new(kind::FETCH).str(tag::URL, url).str(tag::INITIATOR, &initiator(doc));
    f.num(tag::CREDENTIALS, credentials).num(tag::MODE, mode)
}

/// Whether the response of `p`, a stylesheet of the document at `doc`
/// that came, is opaque.
pub(super) fn opaque(p: &Pending, doc: &str) -> bool {
    let origin = |u: &str| Url::parse(u).map(|u| u.origin().ascii_serialization()).ok();
    let home = origin(doc);
    !p.cors && p.urls.iter().any(|u| home.is_none() || origin(u) != home)
}

impl Loader {
    /// Asks for the document's linked stylesheets over the network, as
    /// requests of the document's URL without its query or fragment.
    pub(crate) fn request_sheets(&mut self, conn: &mut NetConn, parsed: &Parsed) -> std::io::Result<()> {
        let Ok(base) = Url::parse(&parsed.url) else { return Ok(()) };
        for s in sheet_sources(&parsed.dom) {
            let SheetSource::Link { href, node, .. } = s else { continue };
            if self.sheets.len() == MAX_SHEETS || self.sheets.contains_key(&href) {
                continue;
            }
            let Ok(u) = base.join(href.trim()) else { continue };
            if !matches!(u.scheme(), "http" | "https") {
                continue;
            }
            let id = conn.fetch(sheet_request(&parsed.dom, node, u.as_str(), base.as_str()))?;
            self.inflight.push((id, Pending::new("stylesheet", "GET", u.as_str().to_owned())));
            self.sheets.insert(href, id);
        }
        Ok(())
    }
}
