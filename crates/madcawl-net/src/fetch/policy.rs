//! What each hop of a request may carry, decided from its initiator: the
//! site context its cookies are read in, whether cookies go with it at
//! all (its credentials mode), and its mode's rules. In CORS mode a hop
//! to another origin than the initiator's carries `Origin` and must be a
//! request that needs no preflight, since none is made, as must one in
//! no-cors mode that is not a navigation; from that hop on
//! every response must pass the CORS check here, so a response another
//! origin did not allow never reaches the requester. In same-origin mode
//! such a hop is refused.
//!
//! A request that is neither a top-level navigation nor in CORS mode
//! carries no cookies to another site than the initiator's (scheme and
//! registrable domain): its response goes to the requester unchecked, so
//! it must not be one only the user's cookies could get. An iframe's
//! document is such a request, its initiator the site for cookies the
//! requester worked out (the top-level document, or an opaque origin
//! when a document between the two is of another site), so another
//! site's cookies are a third party's. Like Safari's default blocking of
//! third-party cookies, the line is the site, not the
//! origin: a page's subresources from its own site's other hosts keep
//! their cookies. In same-origin credentials mode cookies go only while
//! every hop so far stayed on the initiator's origin, so none go on the
//! hop back to it after a redirect left it.

use super::Request;
use crate::cookie::{SiteContext, site_of};
use crate::error::NetError;
use alt_url::{Origin, Url};
use std::time::Instant;

/// Whether cookies go with a request and are stored from its responses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Credentials {
    Omit,
    /// only on hops of the initiator's origin
    SameOrigin,
    #[default]
    Include,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// no rules on where it goes: navigations, and what a page does not read
    #[default]
    NoCors,
    /// a response the page reads, checked by the requester against CORS
    Cors,
    /// only to the initiator's origin
    SameOrigin,
}

fn host_of(url: &Url) -> &str {
    url.host_str().unwrap_or("")
}

fn same_origin(a: &Origin, b: &Origin) -> bool {
    a.is_tuple() && b.is_tuple() && a.ascii_serialization() == b.ascii_serialization()
}

/// The origin requests are made for: the initiator's, or for the user
/// (no initiator) the request's own URL's.
fn origin_of(req: &Request) -> Origin {
    req.initiator.as_ref().unwrap_or(&req.url).origin()
}

pub(super) fn site_context(req: &Request, url: &Url, method: &str) -> SiteContext {
    let Some(init) = &req.initiator else { return SiteContext::SameSite };
    if init.scheme() == url.scheme() && site_of(host_of(init)) == site_of(host_of(url)) {
        SiteContext::SameSite
    } else if req.navigation && !req.nested {
        SiteContext::CrossSiteNavigation { safe: matches!(method, "GET" | "HEAD") }
    } else {
        SiteContext::CrossSite
    }
}

/// Whether the hop to `url` goes to another origin than the initiator's.
pub(super) fn leaves(req: &Request, url: &Url) -> bool {
    !same_origin(&origin_of(req), &url.origin())
}

/// Whether the hop to `url` sends and stores cookies; `left` when it or
/// an earlier hop went to another origin than the initiator's.
pub(super) fn with_cookies(req: &Request, url: &Url, left: bool) -> bool {
    let init = req.initiator.as_ref().unwrap_or(&req.url);
    let same_site = !host_of(init).is_empty() && init.scheme() == url.scheme() && site_of(host_of(init)) == site_of(host_of(url));
    match req.credentials {
        Credentials::Omit => false,
        _ if !same_site && (!req.navigation || req.nested) && req.mode != Mode::Cors => false,
        Credentials::SameOrigin => !left,
        Credentials::Include => true,
    }
}

/// Whether the hop to `url` makes the request's responses CORS-checked
/// from now on: a CORS request's first hop to another origin.
pub(super) fn starts_cors(req: &Request, url: &Url) -> bool {
    req.mode == Mode::Cors && leaves(req, url)
}

/// The request's origin as a CORS check compares it: "null" for an opaque
/// initiator and once a redirect tainted the request.
pub(super) fn checked_origin(req: &Request, tainted: bool) -> String {
    match tainted {
        true => "null".into(),
        false => origin_of(req).ascii_serialization(),
    }
}

/// The value of the one `name` field in `headers`; `None` when there is
/// none or more than one, which a CORS check reads as a combined value
/// no origin matches.
fn single<'h>(headers: &'h [(String, Vec<u8>)], name: &str) -> Option<&'h [u8]> {
    let mut found = headers.iter().filter(|(n, _)| n.eq_ignore_ascii_case(name));
    let first = found.next()?;
    found.next().is_none().then_some(first.1.as_slice())
}

/// The CORS check of a response to a request of `origin` (as
/// `checked_origin` gives it).
pub(super) fn cors_check(req: &Request, origin: &str, headers: &[(String, Vec<u8>)]) -> Result<(), NetError> {
    let include = req.credentials == Credentials::Include;
    let allowed = match single(headers, "access-control-allow-origin") {
        Some(b"*") => !include,
        Some(o) => o == origin.as_bytes() && (!include || single(headers, "access-control-allow-credentials") == Some(b"true")),
        None => false,
    };
    match allowed {
        true => Ok(()),
        false => Err(NetError::Refused(format!("a cross-origin response that does not allow {origin} to read it"))),
    }
}

/// A hop to `url` can be made: of HTTP(S), before the request is
/// cancelled and before its deadline.
pub(super) fn may_go(req: &Request, url: &Url, deadline: Instant) -> Result<(), NetError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(NetError::Scheme(url.scheme().to_owned()));
    }
    if req.cancel.as_ref().is_some_and(|c| c.is_cancelled()) {
        return Err(NetError::Cancelled);
    }
    if Instant::now() >= deadline {
        return Err(NetError::Deadline);
    }
    Ok(())
}

/// The hop to `url` refused by the request's mode.
pub(super) fn check_hop(req: &Request, url: &Url, method: &str, headers: &[(String, Vec<u8>)]) -> Result<(), NetError> {
    if same_origin(&origin_of(req), &url.origin()) {
        return Ok(());
    }
    match req.mode {
        Mode::SameOrigin => Err(NetError::Refused(format!("a same-origin request going to {}", url.origin().ascii_serialization()))),
        Mode::Cors | Mode::NoCors if !req.navigation && !is_simple(method, headers) => {
            Err(NetError::Refused("a cross-origin request that needs a preflight".into()))
        }
        _ => Ok(()),
    }
}

/// The `Origin` header of a hop: on a method other than GET and HEAD,
/// and on every hop of a CORS request from its first to another origin
/// (`cors`); "null" for an opaque initiator and once a redirect tainted
/// the request.
pub(super) fn origin_header(req: &Request, method: &str, tainted: bool, cors: bool) -> Option<String> {
    let send = cors || !matches!(method, "GET" | "HEAD");
    send.then(|| match &req.initiator {
        Some(i) if !tainted => i.origin().ascii_serialization(),
        _ => "null".into(),
    })
}

/// A redirect from `from` to `to` taints the request's origin when it
/// leaves an origin that was not the initiator's already.
pub(super) fn taints(req: &Request, from: &Url, to: &Url) -> bool {
    !same_origin(&from.origin(), &to.origin()) && !same_origin(&origin_of(req), &from.origin())
}

/// A request another origin may get without a preflight: GET, HEAD or
/// POST with CORS-safelisted headers only.
pub fn is_simple(method: &str, headers: &[(String, Vec<u8>)]) -> bool {
    matches!(method, "GET" | "HEAD" | "POST") && headers.iter().all(|(n, v)| is_safelisted(n, v))
}

/// A CORS-safelisted request header.
pub fn is_safelisted(name: &str, value: &[u8]) -> bool {
    if value.len() > 128 {
        return false;
    }
    let unsafe_byte = |c: &u8| (*c < 0x20 && *c != b'\t') || b"\"():<>?@[\\]{}\x7f".contains(c);
    match name.to_ascii_lowercase().as_str() {
        "accept" => !value.iter().any(unsafe_byte),
        "accept-language" | "content-language" => value.iter().all(|&c| c.is_ascii_alphanumeric() || b" *,-.;=".contains(&c)),
        "content-type" => {
            let essence = String::from_utf8_lossy(value.split(|&c| c == b';').next().unwrap_or_default()).trim().to_ascii_lowercase();
            !value.iter().any(unsafe_byte) && matches!(essence.as_str(), "application/x-www-form-urlencoded" | "multipart/form-data" | "text/plain")
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(url: &str, credentials: Credentials, mode: Mode) -> Request {
        let mut r = Request::get(Url::parse(url).unwrap());
        (r.navigation, r.initiator, r.credentials, r.mode) = (false, Some(Url::parse("https://www.example.com/page").unwrap()), credentials, mode);
        r
    }

    #[test]
    fn a_subresource_carries_cookies_within_its_site_only() {
        let cookies = |url: &str, mode| {
            let r = req(url, Credentials::Include, mode);
            with_cookies(&r, &r.url, leaves(&r, &r.url))
        };
        assert!(cookies("https://cdn.example.com/a.js", Mode::NoCors), "another host of the same site");
        assert!(!cookies("https://cdn.example.net/a.js", Mode::NoCors), "another site");
        assert!(!cookies("http://cdn.example.com/a.js", Mode::NoCors), "the site is schemeful");
        assert!(cookies("https://cdn.example.net/a.js", Mode::Cors), "a CORS response is checked");
        let mut nav = req("https://cdn.example.net/", Credentials::Include, Mode::NoCors);
        nav.navigation = true;
        assert!(with_cookies(&nav, &nav.url, true));
        let mut opaque = req("https://www.example.com/", Credentials::Include, Mode::NoCors);
        opaque.initiator = Some(Url::parse("about:blank").unwrap());
        assert!(!with_cookies(&opaque, &opaque.url, true), "an opaque initiator has no site");
    }

    #[test]
    fn an_iframe_document_carries_cookies_only_within_its_site_for_cookies() {
        let mut nav = req("https://cdn.example.net/", Credentials::Include, Mode::NoCors);
        (nav.navigation, nav.nested) = (true, true);
        assert!(!with_cookies(&nav, &nav.url, true), "another site's iframe is a third party");
        assert_eq!(site_context(&nav, &nav.url, "GET"), SiteContext::CrossSite, "not a top-level navigation's");
        let own = Url::parse("https://cdn.example.com/").unwrap();
        assert!(with_cookies(&nav, &own, true));
        assert_eq!(site_context(&nav, &own, "GET"), SiteContext::SameSite, "strict ones too");
        nav.initiator = Some(Url::parse("about:blank").unwrap());
        assert!(!with_cookies(&nav, &own, true), "a document of another site between it and the top");
        assert_eq!(site_context(&nav, &own, "GET"), SiteContext::CrossSite);
        nav.nested = false;
        nav.initiator = Some(Url::parse("https://www.example.com/").unwrap());
        assert_eq!(site_context(&nav, &nav.url, "GET"), SiteContext::CrossSiteNavigation { safe: true });
    }

    #[test]
    fn same_origin_credentials_end_once_a_hop_left_the_origin() {
        let r = req("https://www.example.com/a", Credentials::SameOrigin, Mode::Cors);
        assert!(with_cookies(&r, &r.url, false));
        assert!(!with_cookies(&r, &r.url, true), "back on its origin after a redirect left it");
        let away = Url::parse("https://cdn.example.com/").unwrap();
        assert!(leaves(&r, &away) && !leaves(&r, &r.url));
    }
}
