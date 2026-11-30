//! window.postMessage on JavaScriptCore: messages cloned into the
//! receiving window and delivered in a task as MessageEvents with the
//! sender's origin and window, between a window and itself, its
//! iframes of its origin, and those of another origin through their
//! stand-ins, both ways; the target origin checked at delivery.

use madcawl_bindings::{DomHost, Note};
use madcawl_dom::{Dom, NodeId};
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_net::cookie::site_of;
use madcawl_str::DomString;

fn page(html: &str) -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    assert!(h.set_url("https://a.test/page"));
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
    let url = DomString::from_wtf8(b"messages");
    let src = format!("String((function () {{ try {{ {src} }} catch (x) {{ return 'threw ' + x.name; }} }})())");
    let r = e.evaluate(h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()), "{src} threw: {:?}", h.take_notes());
    let mut b = Vec::new();
    e.to_string(h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.settle(e);
    String::from_utf8(b).unwrap()
}

fn eval(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let realm = h.realm;
    eval_in(e, h, realm, src)
}

fn frame_realms(h: &DomHost<Jsc>) -> Vec<<Jsc as Engine>::Realm> {
    (0..4096).filter_map(NodeId::from_index).filter_map(|n| h.frame_realm(n)).collect()
}

/// A page with an iframe whose document came from `url`.
fn with_frame(url: &str) -> (Jsc, DomHost<Jsc>) {
    let (mut e, mut h) = page(&format!("<iframe src='{url}'></iframe>"));
    let r = h.take_frame_requests(site_of).remove(0);
    h.frame_fetched(r.id, Some((url, b"<p>framed")));
    settle(&mut e, &mut h);
    (e, h)
}

const LOG: &str = "window.log = []; addEventListener('message', e => log.push([JSON.stringify(e.data), e.origin,
  e.source === window, e.ports.length, e instanceof MessageEvent, e.isTrusted, e.lastEventId].join('|')));";

#[test]
fn a_window_posts_to_itself_in_a_task() {
    let (mut e, mut h) = page("<body>");
    let src = format!("{LOG} const o = {{ a: [1] }}; postMessage(o, '*'); o.a.push(2); postMessage('slash');
postMessage('opts', {{ targetOrigin: 'https://a.test' }}); postMessage('undef', undefined); postMessage('three', '*', []);
postMessage('elsewhere', 'https://b.test'); postMessage('port', 'https://a.test:8443');
onmessage = e => log.push('handler ' + e.data); return log.length;");
    assert_eq!(eval(&mut e, &mut h, &src), "0", "delivered in a task");
    settle(&mut e, &mut h);
    let want = [r#"{"a":[1]}"#, r#""slash""#, r#""opts""#, r#""undef""#, r#""three""#]
        .map(|d| format!("{d}|https://a.test|true|0|true|true|,handler {}", d.trim_matches('"').replace(r#"{"a":[1]}"#, "[object Object]")));
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), want.join(","));
    assert_eq!((h.event_loop().pending(), h.event_loop().next_due_in()), (0, None), "nothing left waiting");
    h.close(&mut e);
}

#[test]
fn what_cannot_be_posted_throws_at_once() {
    let (mut e, mut h) = page("<body>");
    let src = "const name = f => { try { f(); return 'none'; } catch (x) { return x.name; } };
return [name(() => postMessage('x', 'not a url')), name(() => postMessage(() => 1, '*')), name(() => postMessage(document, '*')),
  name(() => postMessage()), name(() => postMessage('x', Symbol())), name(() => postMessage('x', { targetOrigin: '' })), postMessage.length].join();";
    assert_eq!(eval(&mut e, &mut h, src), "SyntaxError,DataCloneError,DataCloneError,TypeError,TypeError,SyntaxError,1");
    assert_eq!(h.event_loop().pending(), 0, "nothing queued");
    h.close(&mut e);
}

#[test]
fn a_parent_and_an_iframe_of_its_origin_post_to_each_other() {
    let (mut e, mut h) = page("<iframe srcdoc='<p>in'></iframe>");
    let src = "window.log = []; const w = document.querySelector('iframe').contentWindow;
w.addEventListener('message', e => log.push(['child', e.data.n, e.data.constructor === w.Object, e instanceof w.MessageEvent,
  e.source === window, e.origin].join(' ')));
w.postMessage({ n: 1 }, '*'); w.postMessage({ n: 2 }, 'https://b.test'); return '';";
    eval(&mut e, &mut h, src);
    let child = frame_realms(&h)[0];
    eval_in(&mut e, &mut h, child, "parent.postMessage('up', 'https://a.test'); return '';");
    eval(&mut e, &mut h, "addEventListener('message', e => log.push(['top', e.data, e.origin].join(' '))); return '';");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "child 1 true true true https://a.test,top up https://a.test");
    h.close(&mut e);
}

#[test]
fn an_iframe_of_another_origin_is_posted_to_through_its_stand_in_both_ways() {
    let (mut e, mut h) = with_frame("https://b.test/doc");
    let child = frame_realms(&h)[0];
    let src = "window.got = []; addEventListener('message', e => got.push([e.data.n, e.origin, e.source === parent, e.source === top,
  e.source.closed].join(' '))); return [parent === top, Object.keys(parent).length, (() => { try { parent.document; } catch (x) { return x.name; } })()].join();";
    assert_eq!(eval_in(&mut e, &mut h, child, src), "true,9,SecurityError", "the parent of another origin is a stand-in");
    let src = "window.log = []; const f = document.querySelector('iframe'), w = f.contentWindow;
addEventListener('message', e => log.push([e.data.back, e.origin, e.source === w, e.source === f.contentWindow].join(' ')));
w.postMessage({ n: 1 }, 'https://b.test'); w.postMessage({ n: 2 }, 'https://a.test'); w.postMessage({ n: 3 }, '*'); w.postMessage({ n: 4 }); return '';";
    eval(&mut e, &mut h, src);
    let src = "parent.postMessage({ back: 5 }, 'https://a.test'); parent.postMessage({ back: 6 }, 'https://c.test'); top.postMessage({ back: 7 }, '*'); return '';";
    eval_in(&mut e, &mut h, child, src);
    settle(&mut e, &mut h);
    let got = "1 https://a.test true true false,3 https://a.test true true false";
    assert_eq!(eval_in(&mut e, &mut h, child, "return got.join();"), got, "not to another origin, nor '/' of the sender's");
    let log = "5 https://b.test true true,7 https://b.test true true";
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), log);
    h.close(&mut e);
}

#[test]
fn a_sandboxed_document_posts_with_an_opaque_origin() {
    let (mut e, mut h) = page("<iframe sandbox=allow-scripts srcdoc='<p>boxed'></iframe>");
    let child = frame_realms(&h)[0];
    eval(&mut e, &mut h, "window.log = []; addEventListener('message', e => log.push(e.data + ' ' + e.origin)); return '';");
    eval_in(&mut e, &mut h, child, "parent.postMessage('a', '*'); parent.postMessage('b', '/'); return '';");
    let src = "const w = document.querySelector('iframe').contentWindow; w.postMessage('c', '*'); w.postMessage('d', 'https://a.test'); return '';";
    eval(&mut e, &mut h, src);
    eval_in(&mut e, &mut h, child, "window.got = []; onmessage = e => got.push(e.data + ' ' + e.origin); return '';");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "a null");
    assert_eq!(eval_in(&mut e, &mut h, child, "return got.join();"), "c https://a.test");
    h.close(&mut e);
}

#[test]
fn messages_to_a_window_that_went_are_dropped_and_a_gone_source_is_null() {
    let (mut e, mut h) = page("<iframe srcdoc='<p>a'></iframe><iframe sandbox=allow-scripts srcdoc='<p>b'></iframe>");
    let src = "window.log = []; const [f, g] = document.querySelectorAll('iframe');
f.contentWindow.addEventListener('message', () => log.push('to gone'));
f.contentWindow.postMessage('x', '*'); f.remove(); return '';";
    eval(&mut e, &mut h, src);
    let b = frame_realms(&h)[0];
    eval(&mut e, &mut h, "addEventListener('message', e => log.push(e.data + ' ' + e.source)); return '';");
    eval_in(&mut e, &mut h, b, "parent.postMessage('from b', '*'); return '';");
    eval(&mut e, &mut h, "document.querySelector('iframe').remove(); return '';");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "from b null", "the sender is gone by then");
    h.close(&mut e);
}

#[test]
fn a_window_takes_so_many_messages_waiting_and_notes_the_rest() {
    let (mut e, mut h) = page("<body>");
    let src = "window.n = 0; onmessage = () => n++; for (let i = 0; i < 1030; i++) postMessage(i, '*'); return '';";
    eval(&mut e, &mut h, src);
    let dropped = h.take_notes().into_iter().filter(|n| *n == Note::MessageLimit).count();
    settle(&mut e, &mut h);
    assert_eq!((eval(&mut e, &mut h, "return n;"), dropped), ("1024".to_owned(), 6));
    assert_eq!(eval(&mut e, &mut h, "postMessage(1, '*'); return '';"), "", "room again once delivered");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return n;"), "1025");
    h.close(&mut e);
}

#[test]
fn a_sender_removed_while_its_message_is_cloned_posts_nothing() {
    let (mut e, mut h) = with_frame("https://b.test/doc");
    let child = frame_realms(&h)[0];
    eval(&mut e, &mut h, "window.log = []; addEventListener('message', e => log.push(e.origin)); return '';");
    let src = "parent.postMessage({ get n() { frameElement.remove(); return 1; } }, '*'); return '';";
    eval_in(&mut e, &mut h, child, src);
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.length + ' ' + document.querySelectorAll('iframe').length;"), "0 0", "no message under any origin");
    h.close(&mut e);
}
