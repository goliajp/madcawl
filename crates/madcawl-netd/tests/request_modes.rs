//! A compromised content process, sending whatever frames it likes on
//! either kind of registration, reads no response of another site that
//! the user's cookies got, nor one of another origin that origin did not
//! allow it to read, and sends no request to another origin that would
//! need a preflight, as long as the frames are not navigations. On a page
//! loader's registration a navigation frame still goes unchecked, to any
//! origin and with cookies, so these tests do not cover it. Two ports of
//! 127.0.0.1 are two origins of one site, which share cookies, and
//! `localhost` is another site: `/home` greets only a request carrying
//! the login cookie, and allows no other origin to read it.

mod fixture;

use fixture::{LOGIN_BODY, assert_refused, exchange, guarded, site, status_body, temp_path};
use madcawl_net::wire::{Frame, kind, tag};
use madcawl_netd::Downloads;
use std::os::unix::net::UnixStream;

/// Logs in to `origin` with a navigation on the host's connection `host`,
/// which ends at `/home`.
fn log_in(host: &mut UnixStream, origin: &str) {
    let nav = Frame::new(kind::FETCH)
        .num(tag::ID, 1)
        .str(tag::METHOD, "POST")
        .str(tag::URL, &format!("{origin}/session"))
        .num(tag::NAVIGATION, 1)
        .num(tag::CREDENTIALS, 1)
        .header("content-type", b"application/x-www-form-urlencoded")
        .bytes(tag::BODY, LOGIN_BODY.as_bytes());
    assert_eq!(status_body(&exchange(host, nav)).0, 200);
}

fn error_text(frames: &[Frame]) -> String {
    let last = frames.last().unwrap();
    assert_eq!((last.kind, last.get_num(tag::REFUSED)), (kind::ERROR, None), "{frames:?}");
    last.get_str(tag::MESSAGE).unwrap().to_owned()
}

/// `http://localhost:<port>` for `http://127.0.0.1:<port>`: the same
/// server as another site.
fn elsewhere(origin: &str) -> String {
    origin.replace("127.0.0.1", "localhost")
}

fn home(id: u64, other: &str, initiator: &str) -> Frame {
    Frame::new(kind::FETCH).num(tag::ID, id).str(tag::URL, &format!("{other}/home")).str(tag::INITIATOR, initiator)
}

/// Every way a content process might ask for `<other>/home` with the
/// login cookie, claiming `initiator` of another site.
fn attacks(s: &mut UnixStream, other: &str, initiator: &str) {
    let no_cors = exchange(s, home(10, other, initiator).num(tag::CREDENTIALS, 1).num(tag::MODE, 0));
    assert_eq!(status_body(&no_cors).0, 403, "a no-cors request goes without cookies");
    let modes = [
        home(11, other, initiator).num(tag::CREDENTIALS, 1).num(tag::MODE, 1),
        home(12, other, initiator),
        home(13, other, initiator).num(tag::MODE, 0).num(tag::MODE, 1).num(tag::CREDENTIALS, 1),
    ];
    for (id, f) in (11..).zip(modes) {
        assert!(error_text(&exchange(s, f)).contains("does not allow"), "request {id}: the response is withheld");
    }
    let echo = |id: u64| Frame::new(kind::FETCH).num(tag::ID, id).str(tag::URL, &format!("{other}/echo")).str(tag::INITIATOR, initiator);
    for mode in [None, Some(1), Some(0)] {
        for f in [echo(20).str(tag::METHOD, "PUT"), echo(21).header("x-custom", b"1"), echo(22).str(tag::METHOD, "POST").header("content-type", b"application/json")] {
            let f = mode.map_or(f.clone(), |m| f.num(tag::MODE, m)).num(tag::CREDENTIALS, 1);
            assert!(error_text(&exchange(s, f)).contains("needs a preflight"), "mode {mode:?}");
        }
    }
}

/// Another origin of the page's own site: a no-cors request carries its
/// cookies, as Safari's default does, and a CORS one is still checked.
fn same_site(s: &mut UnixStream, other: &str, initiator: &str) {
    let no_cors = exchange(s, home(30, other, initiator).num(tag::CREDENTIALS, 1).num(tag::MODE, 0));
    assert_eq!(status_body(&no_cors).0, 200);
    let cors = exchange(s, home(31, other, initiator).num(tag::CREDENTIALS, 1).num(tag::MODE, 1));
    assert!(error_text(&cors).contains("does not allow"));
}

#[test]
fn a_page_loaders_non_navigation_requests_get_no_credentialed_response_of_another_site() {
    let (a, b) = (site(), site());
    let mut g = guarded(None);
    // the host's own connection is the kind it hands a process that loads whole pages
    let mut s = g.host();
    log_in(&mut s, &a);
    let theirs = elsewhere(&b);
    log_in(&mut s, &theirs);
    let page = format!("{theirs}/home");
    let own = Frame::new(kind::FETCH).num(tag::ID, 2).str(tag::URL, &page).str(tag::INITIATOR, &page).num(tag::CREDENTIALS, 1);
    assert_eq!(status_body(&exchange(&mut s, own)).0, 200, "its own origin's response, with cookies");
    attacks(&mut s, &a, &page);
    same_site(&mut s, &b, &format!("{a}/home"));
    // it may not speak for an origin it loaded no page of, nor for the user
    let claim = Frame::new(kind::FETCH).num(tag::ID, 3).str(tag::URL, &format!("{b}/home")).num(tag::CREDENTIALS, 1);
    assert_refused(&exchange(&mut s, claim.clone().str(tag::INITIATOR, &format!("{b}/"))));
    assert_refused(&exchange(&mut s, claim));
    let opaque = Frame::new(kind::FETCH).num(tag::ID, 4).str(tag::URL, &page).str(tag::INITIATOR, "about:blank").num(tag::CREDENTIALS, 1);
    assert!(error_text(&exchange(&mut s, opaque)).contains("does not allow null"), "an opaque initiator is no origin's");
}

#[test]
fn a_documents_requests_get_no_credentialed_response_of_another_site() {
    let (a, b) = (site(), site());
    let mut g = guarded(None);
    let mut host = g.host();
    log_in(&mut host, &a);
    let theirs = elsewhere(&b);
    log_in(&mut host, &theirs);
    let page = format!("{theirs}/home");
    let mut s = g.content(&page);
    let own = Frame::new(kind::FETCH).num(tag::ID, 2).str(tag::URL, &page).num(tag::CREDENTIALS, 1);
    assert_eq!(status_body(&exchange(&mut s, own)).0, 200);
    attacks(&mut s, &a, &page);
    assert_refused(&exchange(&mut s, Frame::new(kind::FETCH).num(tag::ID, 3).str(tag::URL, &page).str(tag::INITIATOR, &format!("{a}/"))));
    let mut s = g.content(&format!("{a}/home"));
    same_site(&mut s, &b, &format!("{a}/home"));
}

/// A navigation whose response was saved as a download loaded no page,
/// so its origin is not one the page loader may name.
#[test]
fn a_navigation_that_became_a_download_gives_no_origin() {
    let origin = site();
    let dir = temp_path("dl");
    std::fs::create_dir_all(&dir).unwrap();
    let mut g = guarded(Some(Downloads::with_caps(dir.clone(), 1 << 20, 1 << 20, 10)));
    let mut s = g.host();
    // /away redirects to the attachment on localhost
    let nav = Frame::new(kind::FETCH).num(tag::ID, 1).str(tag::URL, &format!("{origin}/away")).num(tag::NAVIGATION, 1).num(tag::CREDENTIALS, 1);
    assert!(exchange(&mut s, nav).iter().any(|f| f.kind == kind::DOWNLOAD_DONE));
    let echo = |id: u64, initiator: String| Frame::new(kind::FETCH).num(tag::ID, id).str(tag::URL, &format!("{origin}/echo")).str(tag::INITIATOR, &initiator);
    assert_refused(&exchange(&mut s, echo(2, format!("{}/attach", elsewhere(&origin)))));
    let page = Frame::new(kind::FETCH).num(tag::ID, 3).str(tag::URL, &format!("{origin}/echo")).num(tag::NAVIGATION, 1);
    assert_eq!(status_body(&exchange(&mut s, page)).0, 200);
    assert_eq!(status_body(&exchange(&mut s, echo(4, format!("{origin}/")))).0, 200, "a page it did load");
    std::fs::remove_dir_all(&dir).unwrap();
}
