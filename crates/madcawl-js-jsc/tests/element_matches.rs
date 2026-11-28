//! `Element.matches`, `webkitMatchesSelector` and `closest` over the
//! cascade's selector matcher, on JavaScriptCore.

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
    let url = DomString::from_wtf8(b"matches");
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

const PAGE: &str = "<div id=a class='x y'><p id=b><span id=c data-k=v></span></p></div>";

#[test]
fn matches_tests_the_element_itself() {
    let src = "var c = document.getElementById('c');
return [c.matches('span'), c.matches('.x span'), c.matches('div > span'), c.matches('i, span'), c.matches('[data-k=v]'),
  c.matches('#a'), c.webkitMatchesSelector('p > span'), Element.prototype.matches.length].join();";
    assert_eq!(run(PAGE, src), "true,true,false,true,true,false,true,1");
}

#[test]
fn closest_walks_up_from_the_element_itself() {
    let src = "var c = document.getElementById('c');
return [c.closest('span').id, c.closest('p').id, c.closest('.y').id, c.closest('div p').id, c.closest('i'),
  c.closest('html').localName].join();";
    assert_eq!(run(PAGE, src), "c,b,a,b,,html");
}

#[test]
fn a_bad_selector_list_is_a_syntax_error() {
    let src = "var c = document.getElementById('c'), out = [];
for (const s of ['', 'p >', '{}', 'a { color: red }']) {
  for (const f of ['matches', 'closest']) {
    try { c[f](s); out.push('none'); } catch (x) { out.push(x instanceof DOMException && x.name); }
  }
}
return out.join();";
    assert_eq!(run(PAGE, src), ["SyntaxError"; 8].join(","));
}

#[test]
fn a_detached_element_matches_against_its_own_subtree() {
    let src = "var d = document.createElement('div'); d.innerHTML = '<b class=q><i></i></b>';
var i = d.querySelector('i');
return [i.matches('div i'), i.closest('.q').localName, i.closest('body')].join();";
    assert_eq!(run("<p>", src), "true,b,");
}

#[test]
fn scope_is_the_element_the_call_is_made_on() {
    let src = "var a = document.getElementById('a'), b = document.getElementById('b'), c = document.getElementById('c');
return [c.matches(':scope'), c.matches(':scope span'), b.closest(':scope').id, c.closest(':scope > span'),
  c.closest(':root').localName, a.querySelector(':scope > p').id, a.querySelector(':scope > span'),
  a.querySelectorAll(':scope span').length, a.querySelector(':scope'), document.querySelector(':scope').localName,
  document.documentElement.matches(':scope')].join();";
    assert_eq!(run(PAGE, src), "true,false,b,,html,b,,1,,html,true");
}

