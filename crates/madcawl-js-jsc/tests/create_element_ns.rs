//! `document.createElementNS` on JavaScriptCore: the DOM Standard's name
//! and namespace checks, and elements of any namespace and prefix.

use madcawl_bindings::DomHost;
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

fn eval(html: &str, src: &str) -> String {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    h.parse_document(&mut e, html.as_bytes());
    let url = DomString::from_wtf8(b"ns");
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
fn elements_of_the_parsers_namespaces() {
    let src = "var S = 'http://www.w3.org/2000/svg', s = document.createElementNS(S, 'linearGradient'),
  h = document.createElementNS('http://www.w3.org/1999/xhtml', 'DIV'), m = document.createElementNS('http://www.w3.org/1998/Math/MathML', 'mi');
s.setAttribute('id', 'g'); document.body.appendChild(s);
return [s.localName, s.tagName, h.localName, h.tagName, m.localName, s instanceof Element,
  document.getElementById('g') === s, s.style.display = 'none', s.getAttribute('style')].join();";
    assert_eq!(eval("<body>", src), "linearGradient,linearGradient,DIV,DIV,mi,true,true,none,display: none;");
}

#[test]
fn bad_names_and_namespaces_throw_in_the_standard_order() {
    let src = "var out = [], S = 'http://www.w3.org/2000/svg', X = 'http://www.w3.org/2000/xmlns/';
for (const [ns, n] of [[S, ''], [S, 'a b'], [S, ':a'], [S, 'a:'], [null, '1a'], [null, 'a:1'], [S, '_}'], [null, 'p:a'], [null, '1:a'], ['', 'p:a'],
  [S, 'xml:a'], [S, 'xmlns'], [S, 'xmlns:a'], [X, 'a'], [X, 'a:xmlns'],
  [S, 'p:a'], ['urn:x', 'a'], [null, 'a'], [S, 'a:b:c'], ['urn:x', '1:a'], [null, 'a}<'], [X, 'xmlns:a'], [X, 'xmlns'], [null, '\\u0300']]) {
  try { document.createElementNS(ns, n); out.push('ok'); } catch (x) { out.push(x.name); }
}
return out.join();";
    let want = [["InvalidCharacterError"; 7].join(","), ["NamespaceError"; 8].join(","), ["ok"; 9].join(",")].join(",");
    assert_eq!(eval("<body>", src), want);
}

#[test]
fn an_element_keeps_its_namespace_prefix_and_local_name() {
    let src = "const X = 'http://www.w3.org/1999/xhtml', show = e => [e.namespaceURI, e.prefix, e.localName, e.tagName, e.nodeName, e instanceof HTMLElement].join(' ');
return [document.createElementNS('urn:x', 'a:b:c'), document.createElementNS('', 'DiV'), document.createElementNS(X, 'h:span'),
  document.createElementNS('urn:x', 'p:B').cloneNode(), document.body, document.createElement('x:Y')].map(show).join('|');";
    let want = "urn:x a b:c a:b:c a:b:c false|  DiV DiV DiV false|http://www.w3.org/1999/xhtml h span H:SPAN H:SPAN true|\
urn:x p B p:B p:B false|http://www.w3.org/1999/xhtml  body BODY BODY true|http://www.w3.org/1999/xhtml  x:y X:Y X:Y true";
    assert_eq!(eval("<body>", src), want);
}

#[test]
fn collections_selectors_and_markup_see_the_name() {
    let src = "const X = 'http://www.w3.org/1999/xhtml', b = document.body, add = (ns, n) => b.appendChild(document.createElementNS(ns, n));
const [n, u, h] = [add(null, 'i'), add('urn:x', 'a:i'), add(X, 'h:i')], by = s => b.getElementsByTagName(s).length;
const all = s => [...b.querySelectorAll(s)].map(e => [n, u, h].indexOf(e)).join('');
return [by('i'), by('a:i'), by('h:i'), by('H:I'), all('i'), all('|i'), all('*|i'), all('i:first-of-type'), all('i:only-of-type'), b.innerHTML,
  n.isEqualNode(u), u.isEqualNode(document.createElementNS('urn:x', 'a:i')), u.isEqualNode(document.createElementNS('urn:x', 'b:i'))].join(' ');";
    assert_eq!(eval("<body>", src), "1 1 1 1 012 0 012 012 012 <i></i><a:i></a:i><i></i> false true false");
}

#[test]
fn elements_that_only_share_a_name_with_an_html_one_are_plain() {
    let src = "const b = document.body, s = document.createElementNS('urn:x', 'script');
s.textContent = 'window.ran = 1'; b.appendChild(s);
const t = document.createElementNS(null, 'td'); b.appendChild(t); t.innerHTML = '<tr><b>x</b>';
t.setAttribute('AbC', '1');
return [window.ran, t.innerHTML, String(t.firstChild.namespaceURI), t.lastChild.namespaceURI, t.getAttributeNames()].join(' ');";
    assert_eq!(eval("<body>", src), " <tr></tr><b>x</b> null http://www.w3.org/1999/xhtml AbC");
}

#[test]
fn markup_set_on_an_element_of_another_namespace_makes_elements_of_that_namespace() {
    let src = "const x = document.createElementNS('urn:x', 'r'); x.innerHTML = '<item>1</item>';
const i = x.firstChild;
return [i.namespaceURI, i.tagName, i.localName, String(i.prefix), i.textContent].join(' ');";
    assert_eq!(eval("<body>", src), "urn:x item item null 1");
}
