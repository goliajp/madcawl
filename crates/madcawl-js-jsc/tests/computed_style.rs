//! `getComputedStyle` on JavaScriptCore: a read-only CSSStyleDeclaration
//! over an element's computed values or its `::before` / `::after`,
//! read again after the DOM, the stylesheets or the viewport change, a
//! shorthand as its longhands serialize, and a bad pseudo-element an
//! error.

use std::collections::HashMap;

use madcawl_bindings::{Cors, Device, DomHost, LinkKey};
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

fn page(html: &str) -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, html.as_bytes());
    (e, h)
}

/// The result of `src` as a string, or the name of what it threw.
fn eval(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let url = DomString::from_wtf8(b"computed");
    let realm = h.realm;
    let src = format!("String((function () {{ {src} }})())");
    let r = e.evaluate(h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    let r = if Jsc::is_thrown(r.get()) {
        let _sentinel = r.into_raw();
        e.take_exception().expect("an exception")
    } else {
        r
    };
    let mut b = Vec::new();
    e.to_string(h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.settle(e);
    String::from_utf8(b).unwrap()
}

#[test]
fn values_come_from_the_cascade_by_every_name() {
    let (mut e, mut h) = page(
        "<style>p { color: rgb(1, 2, 3); margin: 4px 5px } .x { --gap: 7px; float: left } \
         div { display: none }</style><p id=a class=x style='width: 10px'>x</p><div><span id=s>y</span></div>",
    );
    let src = "var a = document.getElementById('a'), s = getComputedStyle(a), n = getComputedStyle(document.getElementById('s'));
return [s instanceof CSSStyleDeclaration, s === getComputedStyle(a), s.color, s.marginLeft, s['margin-right'],
  s.getPropertyValue('MARGIN-TOP'), s.getPropertyValue('--gap'), s.width, s.cssFloat, s.display, s.length > 50,
  s.item(0), s[0] === s.item(0), String(s[9999]), s.cssText === '', s.getPropertyPriority('color') === '', s.margin, s.padding,
  n.display, n.color].join('|');";
    let want = "true|false|rgb(1, 2, 3)|5px|5px|4px|7px|10px|left|block|true|align-content|true|undefined|true|true|4px 5px|0px|inline|rgb(0, 0, 0)";
    assert_eq!(eval(&mut e, &mut h, src), want);
    h.close(&mut e);
}

#[test]
fn it_is_read_only() {
    let (mut e, mut h) = page("<p id=a>x</p>");
    for change in ["s.color = 'red'", "s.setProperty('color', 'red')", "s.removeProperty('color')", "s.cssText = 'color: red'", "s.cssFloat = 'left'"] {
        let src = format!("var s = getComputedStyle(document.getElementById('a')); try {{ {change}; return 'changed' }} catch (x) {{ return x.name }}");
        assert_eq!(eval(&mut e, &mut h, &src), "NoModificationAllowedError", "{change}");
    }
    assert_eq!(eval(&mut e, &mut h, "return document.getElementById('a').getAttribute('style')"), "null");
    assert_eq!(eval(&mut e, &mut h, "try { getComputedStyle(document) } catch (x) { return x.name }"), "TypeError");
    h.close(&mut e);
}

#[test]
fn it_follows_the_dom_the_stylesheets_and_the_viewport() {
    let (mut e, mut h) = page("<style>.on { color: rgb(0, 128, 0) } @media (max-width: 600px) { p { margin-top: 9px } }</style><p id=a>x</p>");
    let src = "var a = document.getElementById('a'), s = getComputedStyle(a), out = [s.color];
a.className = 'on'; out.push(s.color);
var st = document.createElement('style'); st.textContent = '#a { color: rgb(9, 9, 9) !important }';
document.head.appendChild(st); out.push(s.color);
st.textContent = ''; out.push(s.color);
a.style.color = 'rgb(1, 1, 1)'; out.push(s.color, s.marginTop);
return out.join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "rgb(0, 0, 0)|rgb(0, 128, 0)|rgb(9, 9, 9)|rgb(0, 128, 0)|rgb(1, 1, 1)|16px");
    h.set_viewport(Device { width: 500.0, height: 400.0, ..Device::default() });
    assert_eq!(eval(&mut e, &mut h, "return getComputedStyle(document.getElementById('a')).marginTop"), "9px");
    h.close(&mut e);
}

#[test]
fn linked_stylesheets_handed_over_apply() {
    let (mut e, mut h) = page("<link rel=stylesheet href=a.css><p id=a>x</p>");
    let read = "return getComputedStyle(document.getElementById('a')).color";
    assert_eq!(eval(&mut e, &mut h, read), "rgb(0, 0, 0)");
    h.set_linked_sheets(HashMap::from([(LinkKey::new("a.css", Cors::None), b"#a { color: rgb(0, 0, 255) }".to_vec())]));
    assert_eq!(eval(&mut e, &mut h, read), "rgb(0, 0, 255)");
    h.close(&mut e);
}

#[test]
fn before_and_after_read_their_own_values() {
    let (mut e, mut h) = page("<style>#a::before { content: 'x'; display: block; color: rgb(5, 5, 5) } #a { color: rgb(7, 7, 7) }</style><p id=a>x</p>");
    let src = "var a = document.getElementById('a'), b = getComputedStyle(a, '::before'), c = getComputedStyle(a, ':after');
var d = getComputedStyle(a, null), u = getComputedStyle(a, '::BEFORE');
return [b.content, b.display, b.color, c.content, c.display, c.color, d.content, d.display, u.content].join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "\"x\"|block|rgb(5, 5, 5)|none|inline|rgb(7, 7, 7)|normal|block|\"x\"");
    h.close(&mut e);
}

#[test]
fn an_element_outside_the_document_reads_empty() {
    let (mut e, mut h) = page("<p id=a>x</p>");
    let src = "var d = document.createElement('div'), s = getComputedStyle(d), out = [JSON.stringify(s.display)];
document.body.appendChild(d); out.push(s.display); return out.join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "\"\"|block");
    h.close(&mut e);
}

#[test]
fn every_longhand_reads_and_every_other_name_is_empty() {
    let (mut e, mut h) = page("<p id=a>x</p>");
    let src = "var s = getComputedStyle(document.getElementById('a')), b = getComputedStyle(document.getElementById('a'), '::before');
var empty = [];
for (var i = 0; i < s.length; i++) { if (s.getPropertyValue(s[i]) === '') empty.push(s[i]); b.getPropertyValue(s[i]); }
return [s.length, empty.join(','), s.getPropertyValue('nope'), s.getPropertyValue('--nope')].join('|');";
    let got = eval(&mut e, &mut h, src);
    let n: usize = got.split('|').next().unwrap().parse().unwrap();
    assert!(n > 50, "{got}");
    assert_eq!(got, format!("{n}|||"), "every longhand has a value, unknown names none");
    h.close(&mut e);
}

#[test]
fn a_pseudo_element_that_is_not_one_throws() {
    let (mut e, mut h) = page("<style>#a { color: rgb(7, 7, 7) }</style><p id=a>x</p>");
    let read = |arg: &str| format!("try {{ return getComputedStyle(document.getElementById('a'), {arg}).color }} catch (x) {{ return x.name }}");
    for (arg, want) in [("':nope'", "TypeError"), ("':marker'", "TypeError"), ("'::'", "TypeError"), ("'::marker'", "rgb(7, 7, 7)"),
        ("':first-line'", "rgb(7, 7, 7)"), ("'before'", "rgb(7, 7, 7)"), ("''", "rgb(7, 7, 7)")] {
        assert_eq!(eval(&mut e, &mut h, &read(arg)), want, "{arg}");
    }
    h.close(&mut e);
}

#[test]
fn attribute_changes_between_reads_restyle_what_they_reach() {
    let (mut e, mut h) = page(
        "<style>.on + p { color: rgb(0, 0, 9) } #k p { margin-top: 3px } [data-x] { float: left }</style><div id=d><p id=a>a</p><p id=b>b</p></div>",
    );
    let src = "var a = document.getElementById('a'), b = document.getElementById('b'), d = document.getElementById('d');
var sa = getComputedStyle(a), sb = getComputedStyle(b), out = [sb.color, sb.marginTop, sa.cssFloat];
a.className = 'on'; out.push(sb.color);
d.id = 'k'; out.push(sb.marginTop);
a.setAttribute('data-x', ''); out.push(sa.cssFloat);
a.className = ''; d.id = 'd'; a.removeAttribute('data-x'); out.push(sb.color, sb.marginTop, sa.cssFloat);
b.style.color = 'rgb(1, 2, 3)'; out.push(sb.color);
return out.join('|');";
    let want = "rgb(0, 0, 0)|16px|none|rgb(0, 0, 9)|3px|left|rgb(0, 0, 0)|16px|none|rgb(1, 2, 3)";
    assert_eq!(eval(&mut e, &mut h, src), want);
    h.close(&mut e);
}

#[test]
fn performance_observer_supports_no_entry_type_yet() {
    let (mut e, mut h) = page("<p>x</p>");
    let src = "var t = PerformanceObserver.supportedEntryTypes; return [Array.isArray(t), t.length, Object.isFrozen(t), t.includes('longtask')].join('|')";
    assert_eq!(eval(&mut e, &mut h, src), "true|0|true|false");
    h.close(&mut e);
}
