//! The documents of a page's iframes, fetched on the page's connection to
//! the network service as navigations of those iframes, not as the
//! page's subresources: the network service records the origin each one
//! ends at, apart from the top-level documents', so the iframe's own
//! requests may name it. A navigation's cookies are read for its site for
//! cookies, the top-level document's URL, or an opaque one when a
//! document between the two is of another site; the network service then
//! sends none to another site than that.

use madcawl_net::wire::{Frame, NESTED_NAVIGATION, kind, tag};

use super::loader::Pending;
use super::net::NetConn;
use super::script_fetch::OPAQUE;
use super::scripts::{MAX_FRAME_DOCUMENTS, Scripting, initiator};

/// An iframe's document a page asks for.
pub struct FrameFetch {
    pub id: u64,
    /// Absolute
    pub url: String,
    /// The URL whose site the navigation's cookies are read for; `None`
    /// for an opaque one
    pub site_for_cookies: Option<String>,
}

impl Scripting {
    /// The iframe documents: fetched as navigations, and read as UTF-8
    /// whatever the charset, at the URL they ended at.
    pub(super) fn frame_documents(&mut self, conn: &mut NetConn, base: &str, inflight: &mut Vec<(u64, Pending)>) -> std::io::Result<()> {
        for r in self.page.frame_requests() {
            match self.url_of(base, &r.url) {
                Some(u) if self.frames_asked < MAX_FRAME_DOCUMENTS => {
                    let net = conn.fetch(frame_navigation(u.as_str(), r.site_for_cookies.as_deref()))?;
                    inflight.push((net, Pending::new("frame", "GET", u.as_str().to_owned())));
                    self.frames.insert(net, r.id);
                    self.frames_asked += 1;
                }
                _ => self.page.frame_fetched(r.id, None),
            }
        }
        let done: Vec<u64> = self.frames.keys().copied().filter(|n| inflight.iter().any(|(i, p)| i == n && p.is_done())).collect();
        for net in done {
            let id = self.frames.remove(&net).expect("a frame fetch");
            let i = inflight.iter().position(|(x, _)| *x == net).expect("its request");
            let (_, p) = inflight.remove(i);
            let text = p.ok_body().map(String::from_utf8_lossy);
            self.page.frame_fetched(id, text.as_deref().map(|t| (p.final_url(), t)));
        }
        Ok(())
    }
}

/// The FETCH of an iframe's document: a navigation of that iframe whose
/// initiator is its site for cookies (`site`, an opaque one for `None`),
/// with credentials.
pub(crate) fn frame_navigation(url: &str, site: Option<&str>) -> Frame {
    let by = site.map_or_else(|| OPAQUE.to_owned(), initiator);
    Frame::new(kind::FETCH).str(tag::URL, url).str(tag::INITIATOR, &by).num(tag::NAVIGATION, NESTED_NAVIGATION).num(tag::CREDENTIALS, 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_iframe_document_is_a_nested_navigation_for_its_site_for_cookies() {
        let f = frame_navigation("https://b.test/doc", Some("https://a.test/page?q=1"));
        let got = (f.get_str(tag::INITIATOR), f.get_num(tag::NAVIGATION), f.get_num(tag::CREDENTIALS), f.field(tag::MODE));
        assert_eq!(got, (Some("https://a.test/page"), Some(2), Some(1), None));
        assert_eq!(frame_navigation("https://b.test/doc", None).get_str(tag::INITIATOR), Some("about:blank"), "an opaque site");
    }
}
