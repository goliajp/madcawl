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
//! included. A cors response is basic or cors, readable either way. A
//! `data:` URL's sheet is its decoded body, never opaque, as Fetch
//! gives a data: URL a basic response in every mode; the media type is
//! not checked, as it is not for a sheet fetched.

use madcawl_css::style::{Cors, SheetSource, sheet_sources};
use madcawl_net::fetch::Destination;
use madcawl_net::wire::{Frame, kind, tag};
use madcawl_net::{Url, data_url};

use super::doc::Parsed;
use super::loader::{Loader, MAX_SHEETS, Pending};
use super::net::NetConn;
use super::scripts::initiator;

/// Where the sheet a link names comes from.
pub(super) enum SheetAt {
    Net(Url),
    Data(Vec<u8>),
    /// A URL that does not parse, of a scheme not fetched, or a `data:`
    /// URL that does not decode
    Fails,
}

/// Where the sheet `href` names, of the document at `base`, comes from.
pub(super) fn sheet_at(base: &Url, href: &str) -> SheetAt {
    let Ok(u) = base.join(href.trim()) else { return SheetAt::Fails };
    match u.scheme() {
        "http" | "https" => SheetAt::Net(u),
        "data" => data_url::body(u.as_str()).map_or(SheetAt::Fails, SheetAt::Data),
        _ => SheetAt::Fails,
    }
}

/// The FETCH of a stylesheet at `url` a link of `cors` mode names, of
/// the document at `doc`.
pub(super) fn sheet_request(cors: Cors, url: &str, doc: &str) -> Frame {
    // wire values: credentials 1 include, 2 same-origin; mode 0 no-cors, 1 cors
    let (credentials, mode) = match cors {
        Cors::None => (1, 0),
        Cors::Anonymous => (2, 1),
        Cors::UseCredentials => (1, 1),
    };
    let f = Frame::new(kind::FETCH).str(tag::URL, url).str(tag::INITIATOR, &initiator(doc));
    f.num(tag::CREDENTIALS, credentials).num(tag::MODE, mode).num(tag::DESTINATION, Destination::Style.wire())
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
            let SheetSource::Link { key, .. } = s else { continue };
            if self.sheets.len() + self.data_sheets.len() == MAX_SHEETS || self.sheets.contains_key(&key) || self.data_sheets.contains_key(&key) {
                continue;
            }
            match sheet_at(&base, &key.href) {
                SheetAt::Net(u) => {
                    let id = conn.fetch(sheet_request(key.cors, u.as_str(), base.as_str()))?;
                    self.inflight.push((id, Pending::new("stylesheet", "GET", u.as_str().to_owned())));
                    self.sheets.insert(key, id);
                }
                SheetAt::Data(body) => {
                    self.data_sheets.insert(key, body);
                }
                SheetAt::Fails => {}
            }
        }
        Ok(())
    }
}
