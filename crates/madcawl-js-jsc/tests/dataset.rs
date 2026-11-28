//! `dataset`, the DOMStringMap over an element's data-* attributes, on
//! JavaScriptCore.

use madcawl_bindings::DomHost;
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

/// The result of `src` as a string, run after the page of `html` loaded.
fn run(html: &str, src: &str) -> String {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, html.as_bytes());
    while h.run_tasks(&mut e, 100) != 0 {}
    let url = DomString::from_wtf8(b"dataset");
    let realm = h.realm;
    let src = format!("String((function () {{ {src} }})())");
    let r = e.evaluate(&mut h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()));
    let mut b = Vec::new();
    e.to_string(&mut h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.close(&mut e);
    String::from_utf8(b).unwrap()
}

#[test]
fn reads_follow_the_attributes_live() {
    let html = "<div id=d data-foo-bar=1 data-x=2 data-Up=3 data-a--b=4 data-=5 title=t></div>";
    let src = "var d = document.getElementById('d'), s = d.dataset, out = [s === d.dataset, s instanceof DOMStringMap];
out.push(s.fooBar, s.x, s.up, s['a-B'], s[''], s.title, 'x' in s, 'y' in s);
d.setAttribute('data-y', 'new'); out.push(s.y);
d.removeAttribute('data-x'); out.push(s.x, 'x' in s);
return out.join('|');";
    assert_eq!(run(html, src), "true|true|1|2|3|4|5||true|false|new||false");
}

#[test]
fn writes_and_deletes_change_the_attributes() {
    let src = "var d = document.createElement('div'), s = d.dataset, out = [];
s.fooBar = 7; s.x = null; s['a-1'] = 'q';
out.push(d.getAttribute('data-foo-bar'), d.getAttribute('data-x'), d.getAttribute('data-a-1'), typeof s.fooBar);
out.push(delete s.fooBar, d.hasAttribute('data-foo-bar'), delete s.nothing, delete s.x);
try { s['a-b'] = 1; out.push('none'); } catch (x) { out.push(x.name); }
try { s['a b'] = 1; out.push('none'); } catch (x) { out.push(x.name); }
return out.join('|') + '|' + d.outerHTML;";
    assert_eq!(run("<p>", src), "7|null|q|string|true|false|true|true|SyntaxError|InvalidCharacterError|<div data-a-1=\"q\"></div>");
}

#[test]
fn names_shadow_the_prototype_and_are_listed() {
    let html = "<div id=d data-to-string=a data-constructor=b data-one=1></div>";
    let src = "var s = document.getElementById('d').dataset, keys = [];
for (const k in s) keys.push(k);
return [s.toString, s.constructor, keys.join(), Object.keys(s).join(), JSON.stringify(s), String(Object.getPrototypeOf(s) === DOMStringMap.prototype),
  JSON.stringify(Object.getOwnPropertyDescriptor(s, 'one')), JSON.stringify(Object.getOwnPropertyDescriptor(s, 'two'))].join('|');";
    // the framework describes a name as read-only and not enumerable,
    // where the standard has it writable and enumerable
    let desc = "{\"value\":\"1\",\"writable\":false,\"enumerable\":false,\"configurable\":true}";
    let want = format!("a|b|toString,constructor,one|toString,constructor,one|{{\"toString\":\"a\",\"constructor\":\"b\",\"one\":\"1\"}}|true|{desc}|");
    assert_eq!(run(html, src), want);
}

#[test]
fn every_element_has_one_and_keeps_it() {
    let src = "var svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); svg.dataset.k = 'v';
var d = document.createElement('div'); d.dataset.mark = 1; var s = d.dataset; s.extra = 'e';
d = null; s = null;
return [svg.getAttribute('data-k'), typeof document.body.dataset, Object.keys(document.body.dataset).length].join();";
    assert_eq!(run("<body>", src), "v,object,0");
}
