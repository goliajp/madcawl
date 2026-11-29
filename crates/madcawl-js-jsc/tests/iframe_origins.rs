//! The origin of an iframe's document: one of another origin than its
//! parent's loads with that origin, is fetched as a navigation whose
//! site for cookies is the top-level document's while every document
//! between them is of its site, and makes its own requests with its
//! origin; one in a sandbox without `allow-same-origin`, and every
//! navigable below it, has an opaque origin and makes requests with none.

use madcawl_bindings::{DomHost, FrameRequest, Mode};
use madcawl_dom::{Dom, NodeId};
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_net::cookie::site_of;
use madcawl_str::DomString;

const PAGE: &str = "https://a.test/dir/page?q=1";

fn page(html: &str) -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    assert!(h.set_url(PAGE));
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, html.as_bytes());
    settle(&mut e, &mut h);
    (e, h)
}

fn settle(e: &mut Jsc, h: &mut DomHost<Jsc>) {
    while h.run_tasks(e, 100) != 0 {}
}

/// `src` run as a function body in `realm`, its result as a string.
fn eval_in(e: &mut Jsc, h: &mut DomHost<Jsc>, realm: <Jsc as Engine>::Realm, src: &str) -> String {
    let url = DomString::from_wtf8(b"origins");
    let src = format!("String((function () {{ try {{ {src} }} catch (x) {{ return 'threw ' + x; }} }})())");
    let r = e.evaluate(h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()), "{src} threw: {:?}", h.take_notes());
    let mut b = Vec::new();
    e.to_string(h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.settle(e);
    String::from_utf8(b).unwrap()
}

/// The realms of every iframe with a navigable, in the order the
/// iframes were made, nested ones included.
fn frame_realms(h: &DomHost<Jsc>) -> Vec<<Jsc as Engine>::Realm> {
    (0..4096).filter_map(NodeId::from_index).filter_map(|n| h.frame_realm(n)).collect()
}

/// Each request asked for as (url, site for cookies).
fn requests(h: &mut DomHost<Jsc>) -> Vec<(String, Option<String>)> {
    h.take_frame_requests(site_of).into_iter().map(|r: FrameRequest| (r.url, r.site_for_cookies)).collect()
}

const SEND: &str = "const x = new XMLHttpRequest(); x.open('GET', '/api'); x.send(); fetch('https://a.test/data'); return '';";

fn some(s: &str) -> Option<String> {
    Some(s.to_owned())
}

#[test]
fn a_document_of_another_origin_loads_with_it_and_requests_as_it() {
    let (mut e, mut h) = page("<iframe src='https://b.test/doc'></iframe><script>window.log = [];
document.querySelector('iframe').onload = function () { log.push('load:' + this.contentDocument); };</script>");
    let asked = h.take_frame_requests(site_of);
    assert_eq!(asked.iter().map(|r| (r.url.clone(), r.site_for_cookies.clone())).collect::<Vec<_>>(), [("https://b.test/doc".into(), some(PAGE))]);
    let blank = frame_realms(&h)[0];
    eval_in(&mut e, &mut h, blank, "const x = new XMLHttpRequest(); x.open('GET', '/api'); x.send(); return '';");
    let got: Vec<_> = h.take_fetches().into_iter().map(|r| (r.url, r.initiator)).collect();
    assert_eq!(got, [("https://a.test/api".to_owned(), None)], "its about:blank is not of the parent's origin meanwhile");
    h.frame_fetched(asked[0].id, Some(("https://b.test/doc?x", b"<body><iframe></iframe>")));
    settle(&mut e, &mut h);
    let top = h.realm;
    let src = "var f = document.querySelector('iframe'); return [log.join(), f.contentDocument, String(f.contentWindow.closed)].join();";
    assert_eq!(eval_in(&mut e, &mut h, top, src), "load:null,,false", "the parent still does not reach it");
    let realms = frame_realms(&h);
    assert_eq!(realms.len(), 2, "the document and the about:blank in it");
    let src = "return [document.body.childNodes.length, document.querySelector('iframe').contentDocument !== null].join();";
    assert_eq!(eval_in(&mut e, &mut h, realms[0], src), "1,true", "of one origin with the about:blank below it");
    for realm in realms {
        eval_in(&mut e, &mut h, realm, SEND);
    }
    let got: Vec<_> = h.take_fetches().into_iter().map(|r| (r.destination, r.url, r.initiator, r.mode)).collect();
    let b = some("https://b.test/doc?x");
    let want = [
        ("xhr", "https://b.test/api".to_owned(), b.clone(), Mode::Cors),
        ("fetch", "https://a.test/data".to_owned(), b.clone(), Mode::Cors),
        ("xhr", "https://b.test/api".to_owned(), b.clone(), Mode::Cors),
        ("fetch", "https://a.test/data".to_owned(), b, Mode::Cors),
    ];
    assert_eq!(got, want, "its own origin, which the about:blank inherits");
    h.close(&mut e);
}

#[test]
fn a_redirect_to_another_origin_gives_the_document_that_origin() {
    let (mut e, mut h) = page("<iframe src=r></iframe>");
    let r = h.take_frame_requests(site_of).remove(0);
    assert_eq!((r.url.as_str(), r.site_for_cookies.as_deref()), ("https://a.test/dir/r", Some(PAGE)));
    h.frame_fetched(r.id, Some(("https://c.test/landed", b"<p>elsewhere")));
    settle(&mut e, &mut h);
    let top = h.realm;
    assert_eq!(eval_in(&mut e, &mut h, top, "return String(document.querySelector('iframe').contentDocument);"), "null");
    let realm = frame_realms(&h)[0];
    eval_in(&mut e, &mut h, realm, SEND);
    let got: Vec<_> = h.take_fetches().into_iter().map(|r| (r.url, r.initiator)).collect();
    let c = some("https://c.test/landed");
    assert_eq!(got, [("https://c.test/api".to_owned(), c.clone()), ("https://a.test/data".to_owned(), c)]);
    h.close(&mut e);
}

#[test]
fn a_sandboxed_document_and_every_one_below_it_have_an_opaque_origin() {
    let (mut e, mut h) = page("<iframe sandbox=allow-scripts src=boxed></iframe><iframe sandbox='allow-same-origin' src=open></iframe>");
    let asked = h.take_frame_requests(site_of);
    let urls: Vec<_> = asked.iter().map(|r| (r.url.as_str(), r.site_for_cookies.as_deref())).collect();
    assert_eq!(urls, [("https://a.test/dir/boxed", Some(PAGE)), ("https://a.test/dir/open", Some(PAGE))], "made by the page");
    h.frame_fetched(asked[0].id, Some(("https://a.test/dir/boxed", b"<iframe src=inner></iframe><iframe srcdoc=x></iframe>")));
    h.frame_fetched(asked[1].id, Some(("https://a.test/dir/open", b"<p>open")));
    settle(&mut e, &mut h);
    assert_eq!(requests(&mut h), [("https://a.test/dir/inner".to_owned(), None)], "below an opaque origin");
    let top = h.realm;
    let src = "var [s, o] = document.querySelectorAll('iframe'); return [s.contentDocument, o.contentDocument.body.textContent].join();";
    assert_eq!(eval_in(&mut e, &mut h, top, src), ",open", "allow-same-origin keeps the parent's origin");
    let realms = frame_realms(&h);
    assert_eq!(realms.len(), 4, "boxed, open, and inner and the srcdoc in boxed");
    for &realm in &realms {
        eval_in(&mut e, &mut h, realm, "const x = new XMLHttpRequest(); x.open('GET', '/api'); x.send(); return '';");
    }
    let got: Vec<_> = h.take_fetches().into_iter().map(|r| r.initiator).collect();
    assert_eq!(got, [None, some("https://a.test/dir/open"), None, None], "a sandbox's documents make requests with no origin");
    h.close(&mut e);
}

#[test]
fn a_nested_navigation_is_for_the_top_level_site_only_through_documents_of_that_site() {
    let (mut e, mut h) = page("<iframe src='https://sub.a.test/mid'></iframe><iframe src='https://t.test/mid'></iframe>");
    let asked = h.take_frame_requests(site_of);
    let got: Vec<_> = asked.iter().map(|r| (r.url.as_str(), r.site_for_cookies.as_deref())).collect();
    assert_eq!(got, [("https://sub.a.test/mid", Some(PAGE)), ("https://t.test/mid", Some(PAGE))]);
    h.frame_fetched(asked[0].id, Some(("https://sub.a.test/mid", b"<iframe src='https://b.test/deep'></iframe>")));
    h.frame_fetched(asked[1].id, Some(("https://t.test/mid", b"<iframe src='https://t.test/deep'></iframe><iframe src='https://a.test/deep'></iframe>")));
    settle(&mut e, &mut h);
    let asked = h.take_frame_requests(site_of);
    let got: Vec<_> = asked.iter().map(|r| (r.url.as_str(), r.site_for_cookies.as_deref())).collect();
    let want = [("https://b.test/deep", Some(PAGE)), ("https://t.test/deep", None), ("https://a.test/deep", None)];
    assert_eq!(got, want, "through a document of the top's site; not through a tracker's, even into its own site or the top's");
    h.frame_fetched(asked[0].id, Some(("https://b.test/deep", b"<iframe src='https://a.test/deepest'></iframe>")));
    settle(&mut e, &mut h);
    assert_eq!(requests(&mut h), [("https://a.test/deepest".to_owned(), None)], "three levels down, past another site");
    h.close(&mut e);
}
