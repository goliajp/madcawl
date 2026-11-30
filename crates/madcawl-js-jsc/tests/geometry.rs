//! Element geometry on JavaScriptCore: getBoundingClientRect,
//! getClientRects, the client, scroll and offset sizes from the
//! document's layout, laid out again only after a change, and the
//! rectangles of Geometry Interfaces.

use madcawl_bindings::{Device, DomHost};
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

fn page(html: &str) -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    assert!(h.set_url("https://a.test/"));
    h.install_window(&mut e);
    h.parse_document(&mut e, html.as_bytes());
    (e, h)
}

/// The result of the function body `src` as a string.
fn eval(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let url = DomString::from_wtf8(b"geometry");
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

const BOXES: &str = "<!doctype html><style>
body { margin: 0 }
#a { margin: 10px 20px; width: 100px; height: 50px; padding: 5px; border: 2px solid black }
#p { position: relative; margin-left: 30px; border-left: 3px solid; height: 40px }
#c { margin-left: 7px; width: 10px; height: 10px }
#s { height: 20px; overflow: hidden }
#s div { height: 90px }
</style><div id=a></div><div id=p><div id=c></div></div><div id=s><div></div></div><div id=none style='display: none'></div>";

#[test]
fn bounding_rects_come_from_layout_and_are_laid_out_again_only_after_a_change() {
    let (mut e, mut h) = page(BOXES);
    let src = "const r = document.getElementById('a').getBoundingClientRect();
return [r instanceof DOMRect, r instanceof DOMRectReadOnly, r.x, r.y, r.width, r.height, r.top, r.right, r.bottom, r.left].join();";
    assert_eq!(eval(&mut e, &mut h, src), "true,true,20,10,114,64,10,134,74,20");
    let layouts = h.script_layouts();
    assert_eq!(layouts, 1);
    eval(&mut e, &mut h, "return document.getElementById('a').getBoundingClientRect().width;");
    assert_eq!(h.script_layouts(), layouts, "nothing changed: the same layout");
    let src = "const a = document.getElementById('a'); a.style.width = '200px'; return a.getBoundingClientRect().width;";
    assert_eq!(eval(&mut e, &mut h, src), "214");
    assert_eq!(h.script_layouts(), layouts + 1);
    h.set_viewport(Device { width: 300.0, height: 200.0, ..Device::default() });
    assert_eq!(eval(&mut e, &mut h, "return document.documentElement.clientWidth;"), "300");
    h.close(&mut e);
}

#[test]
fn client_scroll_and_offset_sizes() {
    let (mut e, mut h) = page(BOXES);
    let src = "const a = document.getElementById('a');
return [a.clientWidth, a.clientHeight, a.clientTop, a.clientLeft, a.offsetWidth, a.offsetHeight, a.offsetTop, a.offsetLeft,
  a.scrollWidth, a.scrollHeight, a.scrollTop, a.offsetParent === document.body].join();";
    assert_eq!(eval(&mut e, &mut h, src), "110,60,2,2,114,64,10,20,110,60,0,true");
    let src = "const c = document.getElementById('c'), s = document.getElementById('s');
return [c.offsetParent.id, c.offsetLeft, c.offsetTop, s.clientHeight, s.scrollHeight].join();";
    assert_eq!(eval(&mut e, &mut h, src), "p,7,0,20,90");
    let src = "const d = document.documentElement;
return [d.clientWidth, d.clientHeight, d.offsetParent === null, document.body.offsetParent === null, d.scrollHeight >= 800].join();";
    assert_eq!(eval(&mut e, &mut h, src), "1280,800,true,true,true");
    let src = "const a = document.getElementById('a'); a.scrollTop = 50; a.scrollLeft = 9; return [a.scrollTop, a.scrollLeft].join();";
    assert_eq!(eval(&mut e, &mut h, src), "0,0");
    h.close(&mut e);
}

#[test]
fn an_element_without_a_box_reads_zero_and_an_inline_one_has_rects_but_no_client_size() {
    let (mut e, mut h) = page("<!doctype html><p id=p>x <span id=s>y</span></p><div id=n style='display: none'><i id=i></i></div>");
    let src = "const n = document.getElementById('n'), i = document.getElementById('i'), d = document.createElement('div');
const r = (el) => { const b = el.getBoundingClientRect(); return [b.x, b.y, b.width, b.height, el.getClientRects().length, el.clientWidth, el.offsetWidth, String(el.offsetParent)].join(' '); };
return [r(n), r(i), r(d)].join('|');";
    let zero = "0 0 0 0 0 0 0 null";
    assert_eq!(eval(&mut e, &mut h, src), format!("{zero}|{zero}|{zero}"));
    let src = "const s = document.getElementById('s'), l = s.getClientRects();
return [l instanceof DOMRectList, l.length >= 1, l[0] instanceof DOMRect, l.item(0) === l[0], l.item(9) === null, s.clientWidth, s.getBoundingClientRect().width > 0].join();";
    assert_eq!(eval(&mut e, &mut h, src), "true,true,true,true,true,0,true");
    h.close(&mut e);
}

#[test]
fn the_root_node_is_the_document_or_the_root_of_a_detached_tree() {
    let (mut e, mut h) = page("<!doctype html><p id=p>x</p>");
    let src = "const p = document.getElementById('p'), d = document.createElement('div'), c = document.createElement('i');
d.append(c);
return [p.getRootNode() === document, p.firstChild.getRootNode({ composed: true }) === document, c.getRootNode() === d, d.getRootNode() === d,
  document.getRootNode() === document, Node.prototype.getRootNode.length].join();";
    assert_eq!(eval(&mut e, &mut h, src), "true,true,true,true,true,0");
    h.close(&mut e);
}

#[test]
fn rectangles_of_geometry_interfaces() {
    let (mut e, mut h) = page("<!doctype html>");
    let src = "const r = new DOMRect(1, 2, -3, 4); r.x = 10;
const o = new DOMRectReadOnly(); const n = new DOMRect(NaN, 0, 1, 1);
o.x = 5;
return [r.x, r.left, r.right, r.top, r.bottom, JSON.stringify(r), o.x, o.width, Number.isNaN(n.left), Number.isNaN(n.right), n.top,
  DOMRect.length, new DOMRect(undefined, '3').y].join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "10|7|10|2|6|{\"x\":10,\"y\":2,\"width\":-3,\"height\":4,\"top\":2,\"right\":10,\"bottom\":6,\"left\":7}|0|0|true|true|0|0|3");
    let src = "try { DOMRect.prototype.toJSON.call({}); return 'no' } catch (x) { return x.name }";
    assert_eq!(eval(&mut e, &mut h, src), "TypeError");
    h.close(&mut e);
}
