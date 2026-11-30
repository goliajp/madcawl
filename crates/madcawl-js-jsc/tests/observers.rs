//! IntersectionObserver and ResizeObserver on JavaScriptCore: their
//! options, their entries at the rendering step of the frame clock, new
//! entries only after the boxes change, whatever changed them (a task,
//! an event the embedder fired), no frame asked for while nothing
//! changes, and the bound on observers.

use madcawl_bindings::{Device, DomHost};
use madcawl_dom::{Dom, NodeId};
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::{DomString, atom};

/// A loaded page of `html` on virtual time.
fn page(html: &str) -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    assert!(h.set_url("https://a.test/"));
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, html.as_bytes());
    while !h.is_loaded() {
        assert_ne!(h.run_tasks(&mut e, 1), 0, "the page loads");
    }
    (e, h)
}

/// The result of the function body `src` as a string.
fn eval(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let url = DomString::from_wtf8(b"observers");
    let realm = h.realm;
    let src = format!("String((function () {{ {src} }})())");
    let r = e.evaluate(h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()), "{src} threw");
    let mut b = Vec::new();
    e.to_string(h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.settle(e);
    String::from_utf8(b).unwrap()
}

/// Script as a task would run it: the host notes what it changed.
fn task(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) {
    let f = format!("setTimeout(function () {{ {src} }}, 0); return '';");
    eval(e, h, &f);
    assert_eq!(h.run_tasks(e, 1), 1);
}

/// Run every frame and task due, until nothing is.
fn settle(e: &mut Jsc, h: &mut DomHost<Jsc>) {
    while h.next_work_in().is_some() {
        h.run_tasks(e, 1);
    }
}

const PAGE: &str = "<!doctype html><style>body { margin: 0 } #a { height: 100px } #far { margin-top: 2000px; height: 10px }
#root { height: 100px; overflow: hidden } #in { height: 100px; margin-top: 50px }</style>
<div id=a></div><div id=root><div id=in></div></div><div id=far></div>";

#[test]
fn intersection_entries_come_at_the_frame_and_again_only_after_a_change() {
    let (mut e, mut h) = page(PAGE);
    let src = "window.log = []; window.$ = (id) => document.getElementById(id);
window.io = new IntersectionObserver(function (es, o) {
  log.push([this === o && o === io, ...es.map((x) => [x.target.id, x.isIntersecting, x.intersectionRatio, x.boundingClientRect.top,
    x.intersectionRect.height, x.rootBounds.width, typeof x.time, x.isVisible].join(' '))].join());
});
io.observe($('a')); io.observe($('far')); io.observe($('a'));
return [log.length, io.takeRecords().length].join();";
    assert_eq!(eval(&mut e, &mut h, src), "0,0", "nothing before the frame");
    settle(&mut e, &mut h);
    let entries = "a true 1 0 100 1280 number false,far false 0 2200 0 1280 number false";
    assert_eq!(eval(&mut e, &mut h, "return log.join('|');"), format!("true,{entries}"));
    assert!(h.next_work_in().is_none(), "nothing changes: no frame is asked for");
    task(&mut e, &mut h, "$('a').style.marginTop = '900px';");
    assert!(h.next_work_in().is_some(), "a change asks for a frame");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.slice(1).join('|');"), "true,a false 0 900 0 1280 number false");
    task(&mut e, &mut h, "document.body.appendChild(document.createElement('p'));");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.length;"), "2", "a change that moves no threshold gives no entry");
    task(&mut e, &mut h, "io.unobserve($('a')); $('a').style.marginTop = '0'; io.disconnect(); io.observe($('far'));");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log[2];"), "true,far false 0 2200 0 1280 number false");
    assert!(h.next_work_in().is_none());
    h.close(&mut e);
}

#[test]
fn an_element_root_clips_and_thresholds_and_margins_move_the_index() {
    let (mut e, mut h) = page(PAGE);
    let src = "window.log = []; window.$ = (id) => document.getElementById(id);
const o = new IntersectionObserver((es) => es.forEach((x) => log.push(x.intersectionRatio, x.rootBounds.height)),
  { root: $('root'), threshold: [1, 0, 0.5], rootMargin: '10px 0px' });
o.observe($('in')); o.observe($('a'));
return [o.root.id, o.rootMargin, o.thresholds.join(' '), Object.isFrozen(o.thresholds), o.scrollMargin, o.delay, o.trackVisibility].join();";
    assert_eq!(eval(&mut e, &mut h, src), "root,10px 0px 10px 0px,0 0.5 1,true,0px 0px 0px 0px,0,false");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "0.6,120,0,120", "60 of the 100px show; a is outside the root");
    let src = "const r = [];
for (const [init, ok] of [[{ rootMargin: '1em' }, 0], [{ rootMargin: '1px 2px 3px 4px 5px' }, 0], [{ threshold: 1.5 }, 0],
    [{ threshold: [0.2, NaN] }, 0], [{ root: window }, 0], [{ rootMargin: '-5% 3PX' }, 1], [{ root: document }, 1], [null, 1], [7, 0],
    [{ rootMargin: '' }, 1], [{ rootMargin: ' \t' }, 1], [{ rootMargin: '1Px 2pX' }, 1], [{ threshold: Infinity }, 0], [{ threshold: -0.5 }, 0]]) {
  try { const o = new IntersectionObserver(() => {}, init); r.push(o.rootMargin); } catch (x) { r.push(x.name); }
}
try { new IntersectionObserver(5); } catch (x) { r.push(x.name); }
return r.join();";
    let want = "SyntaxError,SyntaxError,RangeError,TypeError,TypeError,-5% 3px -5% 3px,0px 0px 0px 0px,0px 0px 0px 0px,TypeError,\
0px 0px 0px 0px,0px 0px 0px 0px,1px 2px 1px 2px,TypeError,RangeError,TypeError";
    assert_eq!(eval(&mut e, &mut h, src), want);
    h.close(&mut e);
}

#[test]
fn resize_entries_report_a_changed_size_once() {
    let (mut e, mut h) = page(
        "<!doctype html><style>body { margin: 0 } #a { width: 100px; height: 50px; padding: 5px; border: 1px solid }</style>
<div id=a></div><div id=n style='display: none'></div>",
    );
    h.set_viewport(Device { width: 800.0, height: 600.0, scale: 2.0, ..Device::default() });
    let src = "window.log = []; window.$ = (id) => document.getElementById(id);
const one = (s) => s.length + ':' + s[0].inlineSize + 'x' + s[0].blockSize;
window.ro = new ResizeObserver(function (es, o) {
  log.push([this === o, ...es.map((x) => [x.target.id, JSON.stringify(x.contentRect), one(x.contentBoxSize), one(x.borderBoxSize),
    one(x.devicePixelContentBoxSize), Object.isFrozen(x.borderBoxSize), x.borderBoxSize[0] instanceof ResizeObserverSize].join(' '))].join());
});
ro.observe($('a')); ro.observe($('n'));
const b = new ResizeObserver((es) => es.forEach((x) => log.push('border ' + one(x.borderBoxSize))));
b.observe($('a'), { box: 'border-box' });
let bad; try { b.observe($('a'), { box: 'margin-box' }); } catch (x) { bad = x.name; }
return bad;";
    assert_eq!(eval(&mut e, &mut h, src), "TypeError");
    settle(&mut e, &mut h);
    let rect = r#"{"x":5,"y":5,"width":100,"height":50,"top":5,"right":105,"bottom":55,"left":5}"#;
    let zero = r#"{"x":0,"y":0,"width":0,"height":0,"top":0,"right":0,"bottom":0,"left":0}"#;
    let first = format!("true,a {rect} 1:100x50 1:112x62 1:200x100 true true,n {zero} 1:0x0 1:0x0 1:0x0 true true|border 1:112x62");
    assert_eq!(eval(&mut e, &mut h, "return log.join('|');"), first, "n has no box: a first entry of size 0");
    task(&mut e, &mut h, "$('a').style.padding = '6px';");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.slice(2).join('|');"), "border 1:114x64", "the content box stayed");
    task(&mut e, &mut h, "$('a').style.width = '80px'; $('n').style.display = 'block'; $('n').style.height = '3px';");
    settle(&mut e, &mut h);
    let a = r#"{"x":6,"y":6,"width":80,"height":50,"top":6,"right":86,"bottom":56,"left":6}"#;
    let n = r#"{"x":0,"y":0,"width":800,"height":3,"top":0,"right":800,"bottom":3,"left":0}"#;
    let want = format!("true,a {a} 1:80x50 1:94x64 1:160x100 true true,n {n} 1:800x3 1:800x3 1:1600x6 true true|border 1:94x64");
    assert_eq!(eval(&mut e, &mut h, "return log.slice(3).join('|');"), want);
    assert!(h.next_work_in().is_none(), "nothing changes: no frame is asked for");
    h.close(&mut e);
}

#[test]
fn observers_with_targets_are_bounded() {
    let (mut e, mut h) = page("<!doctype html><p>x</p>");
    let src = "const os = [];
for (let i = 0; i < 4096; i++) { const o = new ResizeObserver(() => {}); o.observe(document.body); os.push(o); }
let r; try { new IntersectionObserver(() => {}).observe(document.body); r = 'no'; } catch (x) { r = x.name; }
os[0].disconnect();
new IntersectionObserver(() => {}).observe(document.body);
window.os = os;
return r;";
    assert_eq!(eval(&mut e, &mut h, src), "TypeError");
    h.close(&mut e);
}

/// The page's button.
fn button(h: &DomHost<Jsc>) -> NodeId {
    let doc = h.dom.document();
    h.dom.descendants(doc).find(|&n| h.dom.local_name(n) == Some(atom!("button"))).expect("the button")
}

#[test]
fn a_click_that_resizes_a_target_gets_its_entry_with_nothing_else_waiting() {
    let (mut e, mut h) = page("<!doctype html><style>body { margin: 0 } #a { width: 10px; height: 10px }</style><div id=a></div><button id=b>b</button>");
    let src = "window.log = []; const a = document.getElementById('a');
new ResizeObserver((es) => es.forEach((x) => log.push(x.contentRect.width))).observe(a);
document.getElementById('b').addEventListener('click', () => { a.style.width = '30px'; });
document.getElementById('b').addEventListener('keyup', () => { a.style.width = '40px'; });
return '';";
    eval(&mut e, &mut h, src);
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "10");
    assert!(h.next_work_in().is_none(), "nothing waits: no timer, fetch or promise");
    let b = button(&h);
    assert_eq!(h.fire(&mut e, b, atom!("click")), 1);
    assert!(h.next_work_in().is_some(), "the click asks for a frame");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "10,30");
    h.fire_key(&mut e, b);
    assert!(h.next_work_in().is_some(), "the key asks for a frame");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "10,30,40");
    assert!(h.next_work_in().is_none());
    h.close(&mut e);
}

#[test]
fn an_inline_target_reports_size_0_and_a_target_leaving_for_no_box_is_no_change() {
    let (mut e, mut h) = page(PAGE);
    let src = "window.log = []; window.$ = (id) => document.getElementById(id);
const s = document.createElement('span'); s.id = 's'; s.textContent = 'some text'; document.body.appendChild(s);
new ResizeObserver((es) => es.forEach((x) => log.push('ro ' + x.target.id + ' ' + x.contentRect.width + 'x' + x.borderBoxSize[0].inlineSize))).observe(s);
new IntersectionObserver((es) => es.forEach((x) => log.push('io ' + x.target.id + ' ' + x.isIntersecting)), { threshold: [0, 0.5] }).observe($('far'));
return '';";
    eval(&mut e, &mut h, src);
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "ro s 0x0,io far false");
    task(&mut e, &mut h, "$('s').textContent = 'a much longer text than before'; $('far').style.display = 'none';");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.length;"), "2", "an inline box stays at 0; no box is as not intersecting");
    task(&mut e, &mut h, "$('far').style.display = ''; $('far').style.marginTop = '0';");
    settle(&mut e, &mut h);
    assert_eq!(eval(&mut e, &mut h, "return log.slice(2).join();"), "io far true");
    h.close(&mut e);
}
