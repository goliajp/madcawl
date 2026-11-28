//! fetch() with Headers, Request and Response on JavaScriptCore: the
//! requests it hands the embedder, the Response a reply makes, network
//! errors, aborts, bodies and the checks the constructors make.

use madcawl_bindings::{Credentials, DomHost, FetchRequest, FetchResponse, Mode, Redirect};
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

fn page(virtual_time: bool) -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    assert!(h.set_url("https://a.test/dir/page"));
    h.install_window(&mut e);
    if virtual_time {
        h.use_virtual_time();
    }
    h.parse_document(&mut e, b"<body>");
    while h.run_tasks(&mut e, 100) != 0 {}
    (e, h)
}

/// The result of `src` as a string, or what it threw.
fn eval(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let url = DomString::from_wtf8(b"fetch");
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

fn response(status: u16, url: &str, headers: &[(&str, &str)], body: &[u8]) -> FetchResponse {
    FetchResponse {
        status,
        status_text: if status == 200 { "OK".into() } else { "Not Found".into() },
        url: url.into(),
        headers: headers.iter().map(|(n, v)| ((*n).to_owned(), v.as_bytes().to_vec())).collect(),
        body: body.to_vec(),
        cors: !url.starts_with("https://a.test/"),
    }
}

fn run(e: &mut Jsc, h: &mut DomHost<Jsc>) {
    while h.run_tasks(e, 100) != 0 {}
}

/// `src` run, then the tasks, then `after` read as a string.
fn settle_with(e: &mut Jsc, h: &mut DomHost<Jsc>, reply: Option<FetchResponse>) {
    run(e, h);
    let reqs = h.take_fetches();
    assert_eq!(reqs.len(), 1, "one request");
    h.fetch_done(reqs[0].id, reply);
    run(e, h);
}

#[test]
fn a_fetch_goes_to_the_embedder_and_resolves_with_a_response() {
    let (mut e, mut h) = page(true);
    let src = "window.out = []; fetch('data?q=1', { method: 'post', body: 'hi', headers: { 'X-A': ' 1 ', Cookie: 'c' } })
  .then(r => { out.push(r instanceof Response, r.ok, r.status, r.statusText, r.url, r.type, r.redirected, r.headers.get('x-b'),
    r.headers.has('set-cookie'), r.bodyUsed); return r.text(); })
  .then(t => out.push(t)); return 'ok';";
    assert_eq!(eval(&mut e, &mut h, src), "ok");
    run(&mut e, &mut h);
    let reqs = h.take_fetches();
    let want = FetchRequest {
        id: reqs[0].id,
        destination: "fetch",
        method: "POST".into(),
        url: "https://a.test/dir/data?q=1".into(),
        headers: vec![("X-A".into(), b"1".to_vec()), ("Content-Type".into(), b"text/plain;charset=UTF-8".to_vec())],
        body: Some(b"hi".to_vec()),
        initiator: Some("https://a.test/dir/page".into()),
        credentials: Credentials::SameOrigin,
        mode: Mode::Cors,
        redirect: Redirect::Follow,
    };
    assert_eq!(reqs, [want]);
    let headers = [("Content-Type", "text/plain"), ("X-B", "b"), ("x-b", "c"), ("Set-Cookie", "s=1")];
    h.fetch_done(reqs[0].id, Some(response(200, "https://a.test/dir/data?q=1", &headers, b"body \xe2\x9c\x93")));
    run(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return out.join('|');"), "true|true|200|OK|https://a.test/dir/data?q=1|basic|false|b, c|false|false|body \u{2713}");
    assert_eq!(h.fetches_in_flight(), 0);
    h.close(&mut e);
}

#[test]
fn bodies_read_once_as_text_json_bytes_blobs_or_a_stream() {
    let (mut e, mut h) = page(true);
    let src = "window.out = []; fetch('j').then(async r => {
  const c = r.clone(); out.push(JSON.stringify(await r.json()), r.bodyUsed);
  try { await r.text(); } catch (x) { out.push(x.name); }
  const c2 = c.clone(); const b = await c.blob(); out.push(b.size, b.type, new Uint8Array(await c2.arrayBuffer())[0]);
  const s = new Response('streamed').body.getReader(); const first = await s.read(); out.push(new TextDecoder().decode(first.value), (await s.read()).done);
  const nb = new Response(null); out.push(nb.body === null, await nb.text(), nb.bodyUsed);
  try { await fetch('x', { method: 'GET', body: 'no' }); } catch (x) { out.push(x.name); }
}); return '';";
    eval(&mut e, &mut h, src);
    settle_with(&mut e, &mut h, Some(response(200, "https://a.test/dir/j", &[("Content-Type", "Application/JSON")], b"{\"a\":[1]}")));
    assert_eq!(eval(&mut e, &mut h, "return out.join('|');"), "{\"a\":[1]}|true|TypeError|9|application/json|123|streamed|true|true||false|TypeError");
    h.close(&mut e);
}

#[test]
fn a_network_error_rejects_and_another_origin_is_cors() {
    let (mut e, mut h) = page(true);
    eval(&mut e, &mut h, "window.out = []; fetch('https://b.test/x').then(r => out.push('ok'), x => out.push(x.name, x.message)); return '';");
    settle_with(&mut e, &mut h, None);
    assert_eq!(eval(&mut e, &mut h, "return out.join('|');"), "TypeError|Failed to fetch");
    let src = "window.out = []; fetch('https://b.test/x', { credentials: 'include' }).then(r => out.push(r.type, r.headers.get('x-secret'),
  r.headers.get('x-shown'), r.headers.get('content-type'))); return '';";
    eval(&mut e, &mut h, src);
    run(&mut e, &mut h);
    let reqs = h.take_fetches();
    assert_eq!((reqs[0].mode, reqs[0].credentials), (Mode::Cors, Credentials::Include));
    let headers = [("Content-Type", "text/plain"), ("X-Secret", "1"), ("X-Shown", "2"), ("Access-Control-Expose-Headers", "x-shown")];
    h.fetch_done(reqs[0].id, Some(response(200, "https://b.test/x", &headers, b"")));
    run(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return out.join('|');"), "cors||2|text/plain");
    let src = "window.out = []; fetch('https://b.test/x', { headers: { 'X-Custom': '1' } }).catch(x => out.push(x.name));
fetch('https://b.test/y', { mode: 'no-cors' }).catch(x => out.push(x.name)); fetch('z', { redirect: 'manual' }).catch(x => out.push(x.name)); return '';";
    eval(&mut e, &mut h, src);
    run(&mut e, &mut h);
    assert!(h.take_fetches().is_empty(), "a request needing a preflight fails here, unsent");
    assert_eq!(eval(&mut e, &mut h, "return out.sort().join('|');"), "TypeError|TypeError|TypeError");
    h.close(&mut e);
}

#[test]
fn an_abort_rejects_with_the_reason_and_drops_the_request() {
    let (mut e, mut h) = page(true);
    let src = "window.out = []; const c = new AbortController(); fetch('slow', { signal: c.signal }).then(() => out.push('ok'), x => out.push(x.name));
fetch('never', { signal: AbortSignal.abort('why') }).catch(x => out.push(x)); window.c = c; return '';";
    eval(&mut e, &mut h, src);
    run(&mut e, &mut h);
    let reqs = h.take_fetches();
    assert_eq!(reqs.len(), 1, "an aborted signal sends nothing");
    eval(&mut e, &mut h, "c.abort(); return '';");
    run(&mut e, &mut h);
    assert_eq!(h.fetches_in_flight(), 0);
    h.fetch_done(reqs[0].id, Some(response(200, "https://a.test/dir/slow", &[], b"late")));
    run(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return out.join('|');"), "why|AbortError");
    h.close(&mut e);
}

#[test]
fn a_redirect_is_followed_unless_the_request_says_error() {
    let (mut e, mut h) = page(true);
    eval(&mut e, &mut h, "window.out = []; fetch('a').then(r => out.push(r.redirected, r.url)); return '';");
    run(&mut e, &mut h);
    let reqs = h.take_fetches();
    assert_eq!(reqs[0].redirect, Redirect::Follow);
    h.fetch_done(reqs[0].id, Some(response(200, "https://a.test/b#frag", &[], b"")));
    run(&mut e, &mut h);
    // the network service fails it at the redirect, before the next hop
    eval(&mut e, &mut h, "fetch('a', { redirect: 'error' }).catch(x => out.push(x.name)); return '';");
    run(&mut e, &mut h);
    let reqs = h.take_fetches();
    assert_eq!(reqs[0].redirect, Redirect::Error, "the redirect mode goes with the request");
    h.fetch_done(reqs[0].id, None);
    run(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return out.join('|');"), "true|https://a.test/b|TypeError");
    h.close(&mut e);
}

#[test]
fn headers_check_combine_guard_and_iterate() {
    let (mut e, mut h) = page(true);
    let src = "const hs = new Headers([['B', '2'], ['a', '1']]); hs.append('b', '3'); hs.append('Set-Cookie', 'x'); hs.append('set-cookie', 'y');
const out = [[...hs].map(p => p.join('=')).join(';'), hs.get('B'), hs.getSetCookie().join(), [...hs.keys()].join(), JSON.stringify(Object.fromEntries(new Headers({ k: 'v' })))];
for (const f of [() => hs.append('a b', 'x'), () => hs.get('xĀ'), () => new Headers([['only']]), () => new Headers(1), () => Response.error().headers.set('a', 'b')]) {
  try { f(); out.push('none'); } catch (x) { out.push(x.name); }
}
const r = new Request('/p', { headers: { Cookie: 'c', 'X-Ok': '1' } }); out.push([...r.headers.keys()].join(), r.method, r.url, r.mode, r.credentials, r.cache, r.redirect, r.signal instanceof AbortSignal);
const nc = new Request('/p', { mode: 'no-cors', headers: { 'X-No': '1', Accept: 'a' } }); out.push([...nc.headers.keys()].join());
const res = new Response('x', { status: 201, statusText: 'Made', headers: { 'Set-Cookie': 'no' } }); out.push(res.status, res.statusText, res.ok, [...res.headers].join(';'), res.type);
const rd = Response.redirect('/to', 301); out.push(rd.status, rd.headers.get('location'));
for (const f of [() => new Request('http://u:p@a.test/'), () => new Request('/p', { method: 'TRACE' }), () => new Request('/p', { mode: 'navigate' }),
  () => new Response('x', { status: 204 }), () => new Response('', { status: 99 }), () => Response.redirect('/x', 200)]) {
  try { f(); out.push('none'); } catch (x) { out.push(x.name); }
}
return out.join('|');";
    let want = "a=1;b=2, 3;set-cookie=x;set-cookie=y|2, 3|x,y|a,b,set-cookie,set-cookie|{\"k\":\"v\"}|TypeError|TypeError|TypeError|TypeError|TypeError\
|x-ok|GET|https://a.test/p|cors|same-origin|default|follow|true|accept|201|Made|true|content-type,text/plain;charset=UTF-8|default|301|https://a.test/to\
|TypeError|TypeError|TypeError|TypeError|RangeError|RangeError";
    assert_eq!(eval(&mut e, &mut h, src), want);
    h.close(&mut e);
}
