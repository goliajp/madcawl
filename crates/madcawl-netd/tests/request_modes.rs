//! A compromised content process, sending whatever frames it likes on
//! either kind of registration, reads no response of another origin that
//! the user's cookies got, and sends no request to another origin that
//! would need a preflight, as long as the frames are not navigations. On
//! a page loader's registration a navigation frame still goes unchecked,
//! to any origin and with cookies, so these tests do not cover it. The
//! two origins are two ports of 127.0.0.1, which share cookies: `/home`
//! greets only a request carrying the login cookie, and allows no other
//! origin to read it.

mod fixture;

use fixture::{LOGIN_BODY, Guarded, assert_refused, exchange, guarded, site, status_body, temp_path};
use madcawl_net::wire::{Frame, kind, tag};
use madcawl_netd::Downloads;
use std::os::unix::net::UnixStream;

/// Logs in to `origin` with a navigation on the host's own connection,
/// which ends at `/home`; that connection.
fn log_in(g: &mut Guarded, origin: &str) -> UnixStream {
    let mut host = g.host();
    let nav = Frame::new(kind::FETCH)
        .num(tag::ID, 1)
        .str(tag::METHOD, "POST")
        .str(tag::URL, &format!("{origin}/session"))
        .num(tag::NAVIGATION, 1)
        .num(tag::CREDENTIALS, 1)
        .header("content-type", b"application/x-www-form-urlencoded")
        .bytes(tag::BODY, LOGIN_BODY.as_bytes());
    assert_eq!(status_body(&exchange(&mut host, nav)).0, 200);
    host
}

fn error_text(frames: &[Frame]) -> String {
    let last = frames.last().unwrap();
    assert_eq!((last.kind, last.get_num(tag::REFUSED)), (kind::ERROR, None), "{frames:?}");
    last.get_str(tag::MESSAGE).unwrap().to_owned()
}

/// Every way a content process might ask for `<other>/home` with the
/// login cookie, claiming `initiator`.
fn attacks(s: &mut UnixStream, other: &str, initiator: &str) {
    let home = |id: u64| Frame::new(kind::FETCH).num(tag::ID, id).str(tag::URL, &format!("{other}/home")).str(tag::INITIATOR, initiator);
    let no_cors = exchange(s, home(10).num(tag::CREDENTIALS, 1).num(tag::MODE, 0));
    assert_eq!(status_body(&no_cors).0, 403, "a no-cors request goes without cookies");
    for (id, f) in [(11, home(11).num(tag::CREDENTIALS, 1).num(tag::MODE, 1)), (12, home(12)), (13, home(13).num(tag::MODE, 0).num(tag::MODE, 1).num(tag::CREDENTIALS, 1))] {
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

#[test]
fn a_page_loaders_non_navigation_requests_get_no_credentialed_response_of_another_origin() {
    let (a, b) = (site(), site());
    let mut g = guarded(None);
    // the host's own connection is the kind it hands a process that loads whole pages
    let mut s = log_in(&mut g, &a);
    let page = format!("{a}/home");
    let own = Frame::new(kind::FETCH).num(tag::ID, 2).str(tag::URL, &page).str(tag::INITIATOR, &page).num(tag::CREDENTIALS, 1);
    assert_eq!(status_body(&exchange(&mut s, own)).0, 200, "its own origin's response, with cookies");
    attacks(&mut s, &b, &page);
    // it may not speak for an origin it loaded no page of, nor for the user
    let claim = Frame::new(kind::FETCH).num(tag::ID, 3).str(tag::URL, &format!("{b}/home")).num(tag::CREDENTIALS, 1);
    assert_refused(&exchange(&mut s, claim.clone().str(tag::INITIATOR, &format!("{b}/"))));
    assert_refused(&exchange(&mut s, claim));
    let opaque = Frame::new(kind::FETCH).num(tag::ID, 4).str(tag::URL, &page).str(tag::INITIATOR, "about:blank").num(tag::CREDENTIALS, 1);
    assert!(error_text(&exchange(&mut s, opaque)).contains("does not allow null"), "an opaque initiator is no origin's");
}

#[test]
fn a_documents_requests_get_no_credentialed_response_of_another_origin() {
    let (a, b) = (site(), site());
    let mut g = guarded(None);
    drop(log_in(&mut g, &a));
    let page = format!("{a}/home");
    let mut s = g.content(&page);
    let own = Frame::new(kind::FETCH).num(tag::ID, 2).str(tag::URL, &page).num(tag::CREDENTIALS, 1);
    assert_eq!(status_body(&exchange(&mut s, own)).0, 200);
    attacks(&mut s, &b, &page);
    assert_refused(&exchange(&mut s, Frame::new(kind::FETCH).num(tag::ID, 3).str(tag::URL, &page).str(tag::INITIATOR, &format!("{b}/"))));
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
    assert_refused(&exchange(&mut s, echo(2, format!("{}/attach", origin.replace("127.0.0.1", "localhost")))));
    let page = Frame::new(kind::FETCH).num(tag::ID, 3).str(tag::URL, &format!("{origin}/echo")).num(tag::NAVIGATION, 1);
    assert_eq!(status_body(&exchange(&mut s, page)).0, 200);
    assert_eq!(status_body(&exchange(&mut s, echo(4, format!("{origin}/")))).0, 200, "a page it did load");
    std::fs::remove_dir_all(&dir).unwrap();
}
