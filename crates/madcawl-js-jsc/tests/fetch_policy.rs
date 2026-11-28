//! What a fetch() hands the embedder and what its Response shows, on
//! JavaScriptCore: forbidden request headers dropped, the credentials
//! mode and mode as asked, no `Set-Cookie` seen, the bound on requests in
//! flight, a response that passed a CORS check filtered wherever it
//! ended, and the requests of a window or worker that is gone.

use madcawl_bindings::{Credentials, DomHost, FetchResponse, Mode};
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

fn page() -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    assert!(h.set_url("https://a.test/dir/page"));
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, b"<body>");
    run(&mut e, &mut h);
    (e, h)
}

fn run(e: &mut Jsc, h: &mut DomHost<Jsc>) {
    while h.run_tasks(e, 100) != 0 {}
}

/// The result of `src` as a string, or what it threw.
fn eval(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let url = DomString::from_wtf8(b"fetch-policy");
    let realm = h.realm;
    let src = format!("String((function () {{ try {{ {src} }} catch (x) {{ return 'threw ' + x.name; }} }})())");
    let r = e.evaluate(h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()), "{src} threw");
    let mut b = Vec::new();
    e.to_string(h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.settle(e);
    String::from_utf8(b).unwrap()
}

fn response(url: &str, headers: &[(&str, &str)], cors: bool) -> FetchResponse {
    let headers = headers.iter().map(|(n, v)| ((*n).to_owned(), v.as_bytes().to_vec())).collect();
    FetchResponse { status: 200, status_text: "OK".into(), url: url.into(), headers, body: b"b".to_vec(), cors }
}

#[test]
fn forbidden_headers_are_dropped_and_the_modes_go_as_asked() {
    let (mut e, mut h) = page();
    let src = "fetch('h', { headers: { Cookie: 'c=1', Origin: 'https://evil.test', 'Sec-Fetch-Site': 'none', 'sec-x': '1', 'X-Ok': '1' } });
for (const c of ['omit', 'same-origin', 'include']) fetch('c', { credentials: c });
fetch('m', { mode: 'no-cors' }); fetch('m', { mode: 'same-origin' }); fetch('https://b.test/m'); return '';";
    eval(&mut e, &mut h, src);
    run(&mut e, &mut h);
    let reqs = h.take_fetches();
    let names: Vec<&str> = reqs[0].headers.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["X-Ok"], "Cookie, Origin and Sec- headers are the network service's");
    let credentials: Vec<Credentials> = reqs[1..4].iter().map(|r| r.credentials).collect();
    assert_eq!(credentials, [Credentials::Omit, Credentials::SameOrigin, Credentials::Include]);
    let modes: Vec<Mode> = reqs[4..].iter().map(|r| r.mode).collect();
    assert_eq!(modes, [Mode::SameOrigin, Mode::SameOrigin, Mode::Cors], "no-cors to its own origin goes as same-origin");
    h.close(&mut e);
}

#[test]
fn set_cookie_is_never_seen() {
    let (mut e, mut h) = page();
    let src = "window.out = []; fetch('s').then(r => out.push(r.headers.get('set-cookie'), r.headers.getSetCookie().length,
  r.headers.has('set-cookie2'), [...r.headers.keys()].join())); return '';";
    eval(&mut e, &mut h, src);
    run(&mut e, &mut h);
    let reqs = h.take_fetches();
    let headers = [("Set-Cookie", "a=1"), ("set-cookie", "b=2"), ("Set-Cookie2", "c=3"), ("X-K", "k")];
    h.fetch_done(reqs[0].id, Some(response("https://a.test/dir/s", &headers, false)));
    run(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return out.join('|');"), "|0|false|x-k");
    h.close(&mut e);
}

#[test]
fn past_sixty_four_in_flight_a_fetch_is_a_network_error() {
    let (mut e, mut h) = page();
    let src = "window.out = []; for (let i = 0; i < 65; i++) fetch('n' + i).catch(x => out.push(i, x.name, x.message)); return '';";
    eval(&mut e, &mut h, src);
    run(&mut e, &mut h);
    assert_eq!(h.take_fetches().len(), 64);
    assert_eq!(eval(&mut e, &mut h, "return out.join('|');"), "64|TypeError|Failed to fetch");
    h.close(&mut e);
}

#[test]
fn a_response_that_passed_a_cors_check_is_filtered_even_back_on_the_origin() {
    let (mut e, mut h) = page();
    let src = "window.out = []; fetch('https://b.test/bounce').then(r => out.push(r.type, r.url, r.redirected, r.headers.get('x-secret'),
  r.headers.get('content-type'))); return '';";
    eval(&mut e, &mut h, src);
    run(&mut e, &mut h);
    let reqs = h.take_fetches();
    let headers = [("Content-Type", "text/plain"), ("X-Secret", "1")];
    h.fetch_done(reqs[0].id, Some(response("https://a.test/back", &headers, true)));
    run(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return out.join('|');"), "cors|https://a.test/back|true||text/plain");
    h.close(&mut e);
}

#[test]
fn a_removed_frames_window_fetches_nothing() {
    let (mut e, mut h) = page();
    let src = "window.out = []; const f = document.body.appendChild(document.createElement('iframe')), w = f.contentWindow;
w.fetch('/inflight').then(() => out.push('resolved'), x => out.push('rejected ' + x.name)); window.w = w; f.remove();
try { w.fetch('/after'); out.push('none'); } catch (x) { out.push(x.name); } return '';";
    eval(&mut e, &mut h, src);
    run(&mut e, &mut h);
    assert!(h.take_fetches().is_empty(), "neither goes to the embedder, nor as the top document's");
    assert_eq!(h.fetches_in_flight(), 0);
    assert_eq!(eval(&mut e, &mut h, "return out.join('|');"), "TypeError", "its realm is gone, so the call throws");
    h.close(&mut e);
}

/// `window.spawn(src)`: a worker running `src` from a blob URL, its
/// messages logged in `log`.
const SPAWN: &str = "window.log = []; window.spawn = function (src) {
  const u = URL.createObjectURL(new Blob([src], { type: 'text/javascript' }));
  const w = new Worker(u); URL.revokeObjectURL(u); w.onmessage = e => log.push(e.data); return w;
};";

#[test]
fn a_worker_that_closes_or_is_terminated_drops_its_fetches() {
    let (mut e, mut h) = page();
    eval(&mut e, &mut h, SPAWN);
    let src = "window.k = spawn(`fetch('https://a.test/w1').then(() => postMessage('w1 settled'), () => postMessage('w1 settled'));
onmessage = () => { close(); fetch('https://a.test/w2').then(() => postMessage('w2 ok'), x => postMessage('w2 ' + x.name)); };`); return '';";
    eval(&mut e, &mut h, src);
    run(&mut e, &mut h);
    let reqs = h.take_fetches();
    assert_eq!(reqs.len(), 1);
    assert_eq!(h.fetches_in_flight(), 1);
    eval(&mut e, &mut h, "k.postMessage(0); return '';");
    run(&mut e, &mut h);
    assert_eq!(h.fetches_in_flight(), 0, "close drops the request in flight");
    assert!(h.take_fetches().is_empty(), "a closed worker sends none");
    h.fetch_done(reqs[0].id, Some(response("https://a.test/w1", &[], false)));
    run(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.join('|');"), "w2 TypeError");
    eval(&mut e, &mut h, "window.t = spawn(\"fetch('https://a.test/w3')\"); return '';");
    run(&mut e, &mut h);
    assert_eq!((h.take_fetches().len(), h.fetches_in_flight()), (1, 1));
    eval(&mut e, &mut h, "t.terminate(); return '';");
    assert_eq!(h.fetches_in_flight(), 0, "terminate drops it too");
    h.close(&mut e);
}

