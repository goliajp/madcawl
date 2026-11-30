//! CSSOM's style sheets on JavaScriptCore: `document.styleSheets` in
//! tree order, `sheet` of `<style>` and of a `<link>` once its sheet is
//! handed over, a new sheet each time the element names another or
//! leaves the document, a sheet's members, media and rules, the rules
//! of a sheet whose response was opaque kept from script, and
//! `disabled` taking a sheet out of the cascade computed styles read.

use std::collections::{HashMap, HashSet};

use madcawl_bindings::{Cors, DomHost, LinkKey};
use madcawl_dom::Dom;
use madcawl_js::{Deadline, Engine, ScriptOrigin, Step};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

/// A link's key without `crossorigin`.
fn key(href: &str) -> LinkKey {
    LinkKey::new(href, Cors::None)
}

fn page(html: &str) -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    assert!(h.set_url("https://a.test/dir/page"));
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, html.as_bytes());
    (e, h)
}

/// The result of `src` as a string, or the name of what it threw.
fn eval(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let url = DomString::from_wtf8(b"sheets");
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

const PAGE: &str = "<link rel=stylesheet href=a.css media='screen and (min-width:100px),print' title=main>\
    <link rel=icon href=i.png><link rel='alternate stylesheet' href=alt.css>\
    <style id=s>p > a.x , #y{color:red} @media print{p{margin:0}}</style>\
    <style type=text/plain>p{}</style><p id=p>x</p>";

#[test]
fn a_link_has_a_sheet_once_it_is_handed_over() {
    let (mut e, mut h) = page(PAGE);
    let src = "var l = document.querySelector('link'), i = document.querySelector('link[rel=icon]');
return [String(l.sheet), String(i.sheet), document.styleSheets.length, document.styleSheets[0] === document.getElementById('s').sheet].join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "null|null|1|true");
    h.set_linked_sheets(HashMap::from([(key("a.css"), b"#p { color: rgb(0, 0, 255) }".to_vec())]));
    let src = "var l = document.querySelector('link'), list = document.styleSheets;
return [l.sheet instanceof CSSStyleSheet, l.sheet instanceof StyleSheet, l.sheet === l.sheet, list === document.styleSheets,
  list.length, list[0] === l.sheet, list.item(1) === document.getElementById('s').sheet, String(list[2]), String(list.item(2)),
  l.sheet.href, l.sheet.ownerNode === l, l.sheet.type, l.sheet.title, String(document.getElementById('s').sheet.href),
  String(document.getElementById('s').sheet.title), String(l.sheet.parentStyleSheet), String(l.sheet.ownerRule)].join('|');";
    let want = "true|true|true|true|2|true|true|undefined|null|https://a.test/dir/a.css|true|text/css|main|null|null|null|null";
    assert_eq!(eval(&mut e, &mut h, src), want);
    h.close(&mut e);
}

#[test]
fn a_style_has_a_sheet_while_it_is_in_the_document() {
    let (mut e, mut h) = page("<p id=p>x</p>");
    let src = "var s = document.createElement('style'); s.textContent = 'p { color: red }';
var out = [String(s.sheet), document.styleSheets.length];
document.head.appendChild(s); out.push(s.sheet instanceof CSSStyleSheet, document.styleSheets.length);
var first = s.sheet; first.disabled = true; s.remove(); out.push(String(s.sheet), document.styleSheets.length, String(first.ownerNode));
document.body.appendChild(s); var second = s.sheet; out.push(second === first, second.ownerNode === s, second.disabled, first.disabled);
document.head.appendChild(s); out.push(s.sheet === second, s.sheet === s.sheet, first.cssRules[0].cssText);
var t = s.sheet; s.remove(); document.body.appendChild(s); out.push(s.sheet === t);
return out.join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "null|0|true|1|null|0|null|false|true|false|true|false|true|p { color: red; }|false");
    h.close(&mut e);
}

#[test]
fn media_and_rules_read_as_cssom_gives_them() {
    let (mut e, mut h) = page(PAGE);
    h.set_linked_sheets(HashMap::from([(key("a.css"), b"@import url(b.css);\n#p { color: blue }".to_vec())]));
    let src = "var l = document.querySelector('link').sheet, s = document.getElementById('s').sheet, m = l.media, r = s.cssRules;
return [m === l.media, m.mediaText, m.length, m[0], m.item(1), String(m.item(2)), String(m), s.media.length, s.media.mediaText === '',
  r === s.cssRules, r.length, r[0] instanceof CSSStyleRule, r[0] === r.item(0), r[0].selectorText, r[0].cssText, r[0].type,
  r[1] instanceof CSSStyleRule, r[1] instanceof CSSRule, r[1].type === CSSRule.MEDIA_RULE, JSON.stringify(r[1].cssText),
  r[0].parentStyleSheet === s, String(r[0].parentRule), String(r[2]), l.cssRules.length, l.cssRules[0].cssText].join('|');";
    let want = "true|screen and (min-width: 100px), print|2|screen and (min-width: 100px)|print|null|screen and (min-width: 100px), print\
|0|true|true|2|true|true|p > a.x, #y|p > a.x, #y { color: red; }|1|false|true|true|\"@media print {\\n  p { margin: 0px; }\\n}\"\
|true|null|undefined|2|@import url(\"b.css\");";
    assert_eq!(eval(&mut e, &mut h, src), want);
    h.close(&mut e);
}

#[test]
fn rules_follow_the_text_of_their_sheet() {
    let (mut e, mut h) = page("<style id=s>a { color: red }</style>");
    let src = "var s = document.getElementById('s'), old = s.sheet, r = old.cssRules, first = r[0], out = [r.length, first.cssText];
s.textContent = 'b { margin: 1px } c { }'; var now = s.sheet;
out.push(now === old, String(old.ownerNode), r.length, first.cssText, old.cssRules === r, now.cssRules.length, now.cssRules[1].cssText);
out.push(first.parentStyleSheet === old, s.sheet === now);
s.textContent = ''; out.push(s.sheet.cssRules.length, now.cssRules.length);
return out.join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "1|a { color: red; }|false|null|1|a { color: red; }|true|2|c { }|true|true|0|2");
    h.close(&mut e);
}

#[test]
fn a_disabled_sheet_leaves_the_cascade() {
    let (mut e, mut h) = page("<style id=s>#p { color: rgb(1, 2, 3) }</style><link rel=stylesheet href=a.css><p id=p>x</p>");
    h.set_linked_sheets(HashMap::from([(key("a.css"), b"#p { margin-top: 7px }".to_vec())]));
    let src = "var s = document.getElementById('s').sheet, l = document.querySelector('link').sheet, c = getComputedStyle(document.getElementById('p'));
var out = [s.disabled, c.color, c.marginTop];
s.disabled = true; l.disabled = 1; out.push(s.disabled, l.disabled, c.color, c.marginTop, document.styleSheets.length);
s.disabled = false; out.push(c.color, c.marginTop);
return out.join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "false|rgb(1, 2, 3)|7px|true|true|rgb(0, 0, 0)|16px|2|rgb(1, 2, 3)|16px");
    h.close(&mut e);
}

#[test]
fn the_objects_check_their_receiver() {
    let (mut e, mut h) = page("<style>a{}</style>");
    let src = "var d = Object.getOwnPropertyDescriptor(StyleSheet.prototype, 'href').get, out = [];
for (const f of [() => d.call({}), () => CSSRuleList.prototype.item.call(document.styleSheets, 0), () => new CSSStyleSheet()]) {
  try { f(); out.push('none') } catch (x) { out.push(x.name) }
}
return out.join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "TypeError|TypeError|TypeError");
    h.close(&mut e);
}

#[inline(never)]
fn scrub() {
    let pad = [0u8; 512 * 1024];
    std::hint::black_box(&pad);
}

fn collect(e: &mut Jsc, h: &mut DomHost<Jsc>) {
    scrub();
    e.collect_now();
    while h.collect(e, Deadline::Work(u32::MAX)) != Step::Done {}
}

#[test]
fn a_sheet_lives_with_its_element_and_cycles_through_it_are_freed() {
    let (mut e, mut h) = page("<style id=s>a { color: red } b { }</style>");
    collect(&mut e, &mut h);
    let (nodes, sides) = (h.dom.node_count(), h.side_objects());
    let src = "var s = document.getElementById('s').sheet; s.tag = 'kept'; s.cssRules[1].tag = 'rule'; s.media.tag = 'media';
document.styleSheets.tag = 'list'; s.disabled = true;
for (let i = 0; i < 100; i++) { const el = document.createElement('style'); el.textContent = 'p{}'; document.body.append(el);
  const sh = el.sheet; sh.el = el; el.r = sh.cssRules[0]; el.remove(); }
return 'ok';";
    assert_eq!(eval(&mut e, &mut h, src), "ok");
    assert!(h.side_objects() >= sides + 300, "the loop made its sheets");
    collect(&mut e, &mut h);
    let src = "var s = document.getElementById('s').sheet;
return [s.tag, s.cssRules[1].tag, s.media.tag, document.styleSheets.tag, s.disabled, s.cssRules[1].cssText].join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "kept|rule|media|list|true|b { }");
    assert_eq!(h.dom.node_count(), nodes);
    assert_eq!(h.side_objects(), sides + 5, "s's sheet, media, rule list and rule, and the document's list");
    assert_eq!(h.dom.audit().mismatches(), 0);
    h.close(&mut e);
}

#[test]
fn an_opaque_sheet_keeps_its_rules_from_script() {
    let (mut e, mut h) = page("<link rel=stylesheet href=https://cdn.test/x.css media='(min-width: 1px) and (max-width: 9px), print'>");
    h.set_opaque_sheets(HashSet::from([key("https://cdn.test/x.css")]));
    h.set_linked_sheets(HashMap::from([(key("https://cdn.test/x.css"), b"p { color: red }".to_vec())]));
    let src = "var l = document.querySelector('link').sheet, out = [l.href, l.media.length, l.media[0]];
try { l.cssRules; out.push('read') } catch (x) { out.push(x.name, x instanceof DOMException) }
return out.join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "https://cdn.test/x.css|2|(min-width: 1px) and (max-width: 9px)|SecurityError|true");
    h.close(&mut e);
}

#[test]
fn a_sheet_whose_cors_check_passed_is_readable_and_a_change_of_opacity_makes_a_new_sheet() {
    let (mut e, mut h) = page("<link rel=stylesheet crossorigin href=https://cdn.test/x.css><link rel=stylesheet href='data:text/css,d{}'>");
    let x = LinkKey::new("https://cdn.test/x.css", Cors::Anonymous);
    let sheets = [(x.clone(), "p { } q { }"), (key("data:text/css,d{}"), "d { }")];
    h.set_linked_sheets(sheets.iter().map(|(k, v)| (k.clone(), v.as_bytes().to_vec())).collect::<HashMap<_, _>>());
    let src = "var l = document.querySelector('link'); globalThis.a = l.sheet;
return [a.cssRules.length, document.querySelectorAll('link')[1].sheet.cssRules[0].cssText].join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "2|d { }");
    h.set_opaque_sheets(HashSet::from([x]));
    let src = "var b = document.querySelector('link').sheet, out = [b === a, a.cssRules.length];
try { b.cssRules; out.push('read') } catch (x) { out.push(x.name) }
return out.join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "false|2|SecurityError");
    h.close(&mut e);
}

#[test]
fn a_sheet_toggled_many_times_is_listed_once() {
    let (mut e, mut h) = page("<style id=s>#p { color: rgb(1, 2, 3) }</style><p id=p>x</p>");
    let src = "var s = document.getElementById('s').sheet, c = getComputedStyle(document.getElementById('p'));
for (let i = 0; i < 1000; i++) { s.disabled = true; s.disabled = false; s.disabled = true; c.color }
var off = c.color; s.disabled = false; return [off, c.color].join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "rgb(0, 0, 0)|rgb(1, 2, 3)");
    assert_eq!(h.disabled_sheets_listed(), 0);
    h.close(&mut e);
}

#[test]
fn the_new_sheet_of_a_changed_style_applies_though_the_old_was_disabled() {
    let (mut e, mut h) = page("<style id=s>#p { color: rgb(1, 2, 3) }</style><p id=p>x</p>");
    let src = "var st = document.getElementById('s'), c = getComputedStyle(document.getElementById('p'));
st.sheet.disabled = true; var out = [c.color];
st.textContent = '#p { color: rgb(4, 5, 6) }'; out.push(c.color, st.sheet.disabled);
return out.join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "rgb(0, 0, 0)|rgb(4, 5, 6)|false");
    h.close(&mut e);
}

#[test]
fn a_link_pointed_at_another_delivered_sheet_has_a_new_sheet() {
    let (mut e, mut h) = page("<link rel=stylesheet href=a.css title=t media=print>");
    let sheets = [("a.css", "a { }"), ("b.css", "b { } c { }"), ("data:text/css,d{}", "d { }")];
    h.set_linked_sheets(sheets.iter().map(|(k, v)| (key(k), v.as_bytes().to_vec())).collect::<HashMap<_, _>>());
    let src = "var l = document.querySelector('link'), a = l.sheet, out = [a.cssRules.length, a.title, a.media.mediaText];
l.title = 'u'; l.setAttribute('media', 'screen'); out.push(l.sheet === a, a.title, a.media.mediaText);
l.href = 'b.css'; var b = l.sheet; out.push(b === a, b.cssRules.length, String(a.ownerNode), a.cssRules.length, a.title, a.media.mediaText);
l.href = 'data:text/css,d{}'; out.push(l.sheet.cssRules[0].cssText, l.sheet.href);
return out.join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "1|t|print|true|u|screen|false|2|null|1|u|screen|d { }|data:text/css,d{}");
    h.close(&mut e);
}

#[test]
fn rewriting_a_style_many_times_keeps_its_bookkeeping_bounded() {
    let (mut e, mut h) = page("<style id=s>a { }</style>");
    eval(&mut e, &mut h, "document.getElementById('s').sheet.cssRules.length; return 0");
    collect(&mut e, &mut h);
    let (nodes, sides) = (h.dom.node_count(), h.side_objects());
    let src = "var s = document.getElementById('s'), n = 0;
for (let i = 0; i < 10000; i++) { s.textContent = 'a' + i + ' { }'; n += s.sheet.cssRules.length + s.sheet.media.length; }
return n;";
    assert_eq!(eval(&mut e, &mut h, src), "10000");
    collect(&mut e, &mut h);
    let src = "var s = document.getElementById('s');
for (let i = 0; i < 100; i++) { s.textContent = 'b' + i + ' { }'; s.sheet.cssRules.length }
return 'ok';";
    assert_eq!(eval(&mut e, &mut h, src), "ok");
    collect(&mut e, &mut h);
    let src = "var s = document.getElementById('s'); for (let i = 0; i < 70; i++) { s.textContent = 'c' + i + ' { }'; s.sheet.cssRules.length } return 'ok';";
    for _ in 0..400 {
        assert_eq!(eval(&mut e, &mut h, src), "ok");
        collect(&mut e, &mut h);
    }
    assert_eq!(h.loose_sheet_parts(), 0, "freed parts are forgotten");
    eval(&mut e, &mut h, "document.getElementById('s').sheet.cssRules.length; return 0");
    collect(&mut e, &mut h);
    assert_eq!((h.dom.node_count(), h.side_objects()), (nodes, sides), "nodes and side objects are back where they were");
    h.close(&mut e);
}


#[test]
fn a_rule_keeps_its_let_go_sheet_and_nothing_keeps_them_after() {
    let (mut e, mut h) = page("<style id=s>a { }</style>");
    eval(&mut e, &mut h, "document.getElementById('s').sheet; return 0");
    collect(&mut e, &mut h);
    let (nodes, sides) = (h.dom.node_count(), h.side_objects());
    let src = "var st = document.getElementById('s'); globalThis.r = st.sheet.cssRules[0]; r.parentStyleSheet.tag = 'kept';
st.textContent = 'b { }'; st.sheet; return 'ok';";
    assert_eq!(eval(&mut e, &mut h, src), "ok");
    collect(&mut e, &mut h);
    let src = "return [r.parentStyleSheet.tag, String(r.parentStyleSheet.ownerNode), r.cssText].join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "kept|null|a { }");
    collect(&mut e, &mut h);
    eval(&mut e, &mut h, "delete globalThis.r; document.getElementById('s').sheet; return 0");
    collect(&mut e, &mut h);
    eval(&mut e, &mut h, "return 0");
    collect(&mut e, &mut h);
    assert_eq!((h.dom.node_count(), h.side_objects()), (nodes, sides), "the let-go sheet and its parts are freed");
    h.close(&mut e);
}

#[test]
fn a_link_whose_rel_turns_alternative_or_back_has_a_new_sheet_disabled_as_its_rel_says() {
    let (mut e, mut h) = page("<link rel='alternate stylesheet' href=a.css id=l><p id=p>x</p>");
    h.set_linked_sheets(HashMap::from([(key("a.css"), b"#p { color: rgb(1, 2, 3) }".to_vec())]));
    let src = "var l = document.getElementById('l'), c = getComputedStyle(document.getElementById('p')), a = l.sheet;
var out = [a.disabled, c.color];
l.rel = 'stylesheet'; var b = l.sheet; out.push(b === a, b.disabled, c.color);
l.rel = 'alternate stylesheet'; var d = l.sheet; out.push(d === b, d.disabled, c.color);
d.disabled = false; out.push(c.color); l.rel = 'stylesheet'; out.push(l.sheet.disabled, c.color);
return out.join('|');";
    let want = "true|rgb(0, 0, 0)|false|false|rgb(1, 2, 3)|false|true|rgb(0, 0, 0)|rgb(1, 2, 3)|false|rgb(1, 2, 3)";
    assert_eq!(eval(&mut e, &mut h, src), want);
    h.close(&mut e);
}
