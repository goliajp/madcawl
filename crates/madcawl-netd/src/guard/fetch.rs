//! What a content process's FETCH may ask for. Its initiator must be of
//! an origin the registration speaks for: a document's own, or, on a
//! registration the host made for a process that loads whole pages, one
//! the network process itself fetched a navigation to on it; an opaque
//! one is always allowed, being the least a request can claim. The
//! origins iframes' navigations went to are kept apart from the
//! top-level ones, each set bounded, so that many iframes cannot push
//! out the origin of the page they are in. Its
//! credentials and mode are written back as one value each, the
//! strictest it asked for (`modes`). Besides those, a download: like a
//! link with a `download` attribute, it may ask for a response of its
//! document's origin to be saved; another origin's would be a navigation,
//! which only the host fetches. A response saved because it is an
//! attachment or of a type not shown as a page is always a navigation's,
//! so the host's too. A download it asks for is fetched with redirects
//! refused, since a redirect could take the saved response, and the
//! cookies sent for it, to another origin.

use super::{Binding, Doc, Guard, Token, flag_of, same_site};
use crate::modes::{credentials_of, credentials_value, mode_of, mode_value};
use madcawl_net::Url;
use madcawl_net::wire::{Frame, NESTED_NAVIGATION, kind, tag};
use std::sync::Arc;

/// the FETCH `REDIRECT` value that fails the fetch on a redirect
const REDIRECT_ERROR: u64 = 2;
/// top-level origins remembered per registration, the most recently
/// navigated kept
const MAX_ORIGINS: usize = 16;
/// iframes' origins remembered per registration, as many as one host has
/// navigables, the most recently navigated kept
const MAX_FRAME_ORIGINS: usize = 128;

/// Where the navigations on a page loader's registration went.
#[derive(Default)]
pub(super) struct Origins {
    top: Vec<String>,
    frames: Vec<String>,
}

impl Origins {
    fn allows(&self, u: &Url) -> bool {
        let o = u.origin().ascii_serialization();
        self.top.contains(&o) || self.frames.contains(&o)
    }

    /// Remember `origin`, the oldest of its set going past the bound.
    fn record(&mut self, origin: String, nested: bool) {
        let (set, max) = if nested { (&mut self.frames, MAX_FRAME_ORIGINS) } else { (&mut self.top, MAX_ORIGINS) };
        set.retain(|o| *o != origin);
        if set.len() == max {
            set.remove(0);
        }
        set.push(origin);
    }
}

fn same_origin(a: &Url, b: &Url) -> bool {
    a.scheme() == b.scheme() && a.host_str().is_some() && a.host_str() == b.host_str() && a.port_or_known_default() == b.port_or_known_default()
}

/// A FETCH with one `DOWNLOAD` value, the lowest it carried, when it
/// carried any; refused when it asks to save a response of another origin
/// than the document, and with redirects refused when it asks to save one.
fn screen_download(doc: &Url, mut frame: Frame) -> Result<Frame, &'static str> {
    let Some(asked) = flag_of(&frame, tag::DOWNLOAD).map_err(|()| "a download value other than 0 and 1")? else { return Ok(frame) };
    frame.fields.retain(|(t, _)| *t != tag::DOWNLOAD);
    if asked == 1 && !frame.get_str(tag::URL).and_then(|s| Url::parse(s).ok()).is_some_and(|u| same_origin(&u, doc)) {
        return Err("a download of another origin than the document");
    }
    if asked == 1 {
        frame.fields.retain(|(t, _)| *t != tag::REDIRECT);
        frame = frame.num(tag::REDIRECT, REDIRECT_ERROR);
    }
    Ok(frame.num(tag::DOWNLOAD, asked))
}

/// The one initiator the frame stands for: each it claims must be
/// `allowed` or of an opaque origin, the first of them holds, and
/// `default` when it claims none.
fn initiator_of(frame: &Frame, allowed: impl Fn(&Url) -> bool, default: Option<&Url>) -> Result<Url, &'static str> {
    let mut claimed = None;
    for raw in frame.all(tag::INITIATOR) {
        let url = std::str::from_utf8(raw).ok().and_then(|s| Url::parse(s).ok()).ok_or("an initiator that is not a url")?;
        if url.origin().is_tuple() && !allowed(&url) {
            return Err("an initiator of another origin than the registration speaks for");
        }
        claimed.get_or_insert(url);
    }
    claimed.or_else(|| default.cloned()).ok_or("a request without an initiator")
}

/// The frame with its initiator, navigation flag, credentials and mode
/// replaced by one value each.
fn rewrite(mut frame: Frame, initiator: &Url, navigation: bool) -> Result<Frame, &'static str> {
    let (credentials, mode) = (credentials_of(&frame)?, mode_of(&frame, navigation)?);
    frame.fields.retain(|(t, _)| !matches!(*t, tag::INITIATOR | tag::NAVIGATION | tag::CREDENTIALS | tag::MODE));
    Ok(frame
        .str(tag::INITIATOR, initiator.as_str())
        .num(tag::NAVIGATION, u64::from(navigation))
        .num(tag::CREDENTIALS, credentials_value(credentials))
        .num(tag::MODE, mode_value(mode)))
}

/// A FETCH on a document's registration: never a navigation, its
/// initiator of the document's origin (the document when it claims none),
/// and a download only of the document's origin.
fn for_document(doc: &Url, frame: Frame) -> Result<Frame, &'static str> {
    if frame.all(tag::NAVIGATION).any(|v| v != [0]) {
        return Err("a navigation from a content process");
    }
    let frame = screen_download(doc, frame)?;
    let initiator = initiator_of(&frame, |u| same_origin(u, doc), Some(doc))?;
    rewrite(frame, &initiator, false)
}

/// A FETCH on a registration the host made for a page loader: a
/// top-level navigation goes as sent, unchecked, to any origin and with
/// credentials. An iframe's, when any value says so, also goes to any
/// origin, but names an initiator as any other request does, and is never
/// saved as a download; any other request names an initiator of an origin
/// a navigation on the registration went to.
fn for_pages(origins: &Origins, mut frame: Frame) -> Result<Frame, &'static str> {
    let nested = frame.all(tag::NAVIGATION).any(|v| v == [NESTED_NAVIGATION as u8]);
    if !nested && frame.all(tag::NAVIGATION).any(|v| v != [0]) {
        frame.fields.retain(|(t, _)| *t != tag::NAVIGATION);
        return Ok(frame.num(tag::NAVIGATION, 1));
    }
    let initiator = initiator_of(&frame, |u| origins.allows(u), None)?;
    if nested {
        frame.fields.retain(|(t, _)| !matches!(*t, tag::INITIATOR | tag::NAVIGATION | tag::DOWNLOAD));
        return Ok(frame.str(tag::INITIATOR, initiator.as_str()).num(tag::NAVIGATION, NESTED_NAVIGATION));
    }
    rewrite(frame, &initiator, false)
}

/// A FETCH or cookie frame checked against what the registration speaks
/// for; the reason when it is refused.
pub(super) fn screen(doc: &Doc, frame: Frame) -> Result<Frame, &'static str> {
    match (&doc.url, frame.kind) {
        (Some(url), kind::FETCH) => for_document(url, frame),
        (None, kind::FETCH) => for_pages(&doc.origins, frame),
        (None, _) => Ok(frame),
        (Some(url), _) => match frame.get_str(tag::URL).and_then(|s| Url::parse(s).ok()) {
            Some(u) if same_site(&u, url) => Ok(frame),
            _ => Err("cookies of another site than the document"),
        },
    }
}

/// Where the response of a navigation on a registration went, so that the
/// registration may name that origin as an initiator; whether it is an
/// iframe's.
pub(crate) struct Navigated(Arc<Guard>, Token, bool);

impl Navigated {
    /// The same, for an iframe's navigation when `nested`.
    pub(crate) fn nested(self, nested: bool) -> Navigated {
        Navigated(self.0, self.1, nested)
    }

    pub(crate) fn record(&self, url: &Url) {
        let origin = url.origin();
        if !origin.is_tuple() {
            return;
        }
        let mut docs = self.0.lock();
        let Some(doc) = docs.get_mut(&self.1) else { return };
        doc.origins.record(origin.ascii_serialization(), self.2);
    }
}

impl Binding {
    /// What records the navigations of a connection bound to a
    /// registration of `guard`.
    pub(crate) fn navigations(&self, guard: &Arc<Guard>) -> Option<Navigated> {
        self.token.map(|t| Navigated(guard.clone(), t, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use madcawl_net::wire::kind;

    fn fetch(url: &str, values: &[u64]) -> Frame {
        values.iter().fold(Frame::new(kind::FETCH).str(tag::URL, url), |f, &v| f.num(tag::DOWNLOAD, v))
    }

    #[test]
    fn an_initiator_is_of_the_registrations_origins_or_opaque() {
        let doc = Url::parse("https://www.example.com/page").unwrap();
        let claim = |i: &str| for_document(&doc, Frame::new(kind::FETCH).str(tag::URL, "https://x.test/").str(tag::INITIATOR, i));
        assert!(claim("https://www.example.com/other?q").is_ok() && claim("about:blank").is_ok());
        for other in ["https://cdn.example.com/", "http://www.example.com/", "https://www.example.com:8443/", "bad"] {
            assert!(claim(other).is_err(), "{other}");
        }
        let pages = |origins: &Origins, i: Option<&str>| {
            let f = Frame::new(kind::FETCH).str(tag::URL, "https://x.test/");
            for_pages(origins, i.map_or(f.clone(), |i| f.str(tag::INITIATOR, i)))
        };
        let (none, known) = (Origins::default(), origins(&["https://www.example.com"], &[]));
        assert!(pages(&known, Some("https://www.example.com/a")).is_ok() && pages(&none, Some("about:blank")).is_ok());
        assert!(pages(&none, Some("https://www.example.com/a")).is_err(), "no navigation went there");
        assert!(pages(&known, None).is_err(), "a request without an initiator would be the user's");
        let f = pages(&known, Some("https://www.example.com/a")).unwrap();
        assert_eq!((f.get_num(tag::CREDENTIALS), f.get_num(tag::MODE), f.get_num(tag::NAVIGATION)), (Some(0), Some(1), Some(0)));
    }

    /// What navigations to `top` and iframes' to `frames` leave.
    fn origins(top: &[&str], frames: &[&str]) -> Origins {
        let mut o = Origins::default();
        top.iter().for_each(|u| o.record((*u).to_owned(), false));
        frames.iter().for_each(|u| o.record((*u).to_owned(), true));
        o
    }

    #[test]
    fn an_iframe_s_navigation_stays_one_and_names_an_initiator_on_a_page_loader() {
        let known = origins(&["https://a.test"], &["https://f.test"]);
        let nav = |values: &[u64], initiator: &str| {
            let f = values.iter().fold(Frame::new(kind::FETCH).str(tag::URL, "https://b.test/"), |f, &v| f.num(tag::NAVIGATION, v));
            let f = for_pages(&known, f.str(tag::INITIATOR, initiator).num(tag::DOWNLOAD, 1))?;
            Ok::<_, &str>((f.all(tag::NAVIGATION).map(<[u8]>::to_vec).collect::<Vec<_>>(), f.get_str(tag::INITIATOR).map(str::to_owned), f.field(tag::DOWNLOAD).is_some()))
        };
        let top = Some("https://a.test/page".to_owned());
        assert_eq!(nav(&[NESTED_NAVIGATION], "https://a.test/page"), Ok((vec![vec![2]], top.clone(), false)), "never saved");
        assert_eq!(nav(&[1, NESTED_NAVIGATION], "https://a.test/page"), Ok((vec![vec![2]], top, false)), "the narrower holds");
        assert!(nav(&[NESTED_NAVIGATION], "https://f.test/").is_ok() && nav(&[NESTED_NAVIGATION], "about:blank").is_ok());
        assert!(nav(&[NESTED_NAVIGATION], "https://b.test/").is_err(), "an initiator no navigation went to");
        assert_eq!(nav(&[1, 1], "https://b.test/").map(|(n, _, _)| n), Ok(vec![vec![1]]), "a top-level one is not checked");
        let doc = Url::parse("https://www.example.com/page").unwrap();
        assert!(for_document(&doc, Frame::new(kind::FETCH).str(tag::URL, "https://b.test/").num(tag::NAVIGATION, NESTED_NAVIGATION)).is_err());
    }

    #[test]
    fn iframes_navigating_never_push_out_the_top_level_origins() {
        let frames: Vec<String> = (0..MAX_FRAME_ORIGINS + 20).map(|i| format!("https://f{i}.test")).collect();
        let frames: Vec<&str> = frames.iter().map(String::as_str).collect();
        let o = origins(&["https://a.test"], &frames);
        let allows = |u: &str| o.allows(&Url::parse(u).unwrap());
        assert!(allows("https://a.test/sub"), "the page's own origin stays");
        assert!(allows(&format!("https://f{}.test/", MAX_FRAME_ORIGINS + 19)) && !allows("https://f19.test/"), "the oldest iframes' go");
        let tops: Vec<String> = (0..MAX_ORIGINS + 1).map(|i| format!("https://t{i}.test")).collect();
        let o = origins(&tops.iter().map(String::as_str).collect::<Vec<_>>(), &["https://f.test"]);
        assert!(!o.allows(&Url::parse("https://t0.test/").unwrap()) && o.allows(&Url::parse("https://f.test/").unwrap()));
    }

    #[test]
    fn only_the_documents_origin_may_be_saved() {
        let doc = Url::parse("https://www.example.com/page").unwrap();
        let ok = screen_download(&doc, fetch("https://www.example.com:443/report.pdf", &[1]).num(tag::REDIRECT, 0)).unwrap();
        assert_eq!(ok.all(tag::DOWNLOAD).collect::<Vec<_>>(), [[1]]);
        assert_eq!(ok.all(tag::REDIRECT).collect::<Vec<_>>(), [[2]], "a download never follows a redirect");
        for other in ["https://cdn.example.com/a", "http://www.example.com/a", "https://www.example.com:8443/a", "data:,x", "bad"] {
            assert!(screen_download(&doc, fetch(other, &[1])).is_err(), "{other}");
        }
        // asking for no download, or for both, saves nothing and needs no check
        let low = screen_download(&doc, fetch("https://cdn.example.com/a", &[1, 0])).unwrap();
        assert_eq!(low.all(tag::DOWNLOAD).collect::<Vec<_>>(), [[0]]);
        assert!(low.field(tag::REDIRECT).is_none());
        assert!(screen_download(&doc, fetch("https://cdn.example.com/a", &[])).unwrap().field(tag::DOWNLOAD).is_none());
        assert!(screen_download(&doc, fetch("https://www.example.com/a", &[2])).is_err());
    }
}
