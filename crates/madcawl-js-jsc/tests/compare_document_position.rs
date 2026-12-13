//! Node.compareDocumentPosition and the DOCUMENT_POSITION constants on
//! JavaScriptCore.

use madcawl_bindings::DomHost;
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
    let url = DomString::from_wtf8(b"compare");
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

const TREE: &str = "<!doctype html><div id=a><p id=b><i id=c></i></p><p id=d></p></div>";

#[test]
fn document_doctype_tracks_its_child_and_preserves_its_wrapper() {
    let (mut e, mut h) = page(r#"<!--before--><!DOCTYPE html PUBLIC "public-id" "system-id"><p>body"#);
    let src = r"const declaration = document.doctype;
        const result = [declaration === document.firstChild.nextSibling, declaration instanceof DocumentType,
                        declaration instanceof Node, declaration.nodeType, declaration.ownerDocument === document,
                        declaration.name, declaration.publicId, declaration.systemId];
        document.removeChild(declaration);
        result.push(document.doctype === null, declaration.name);
        return result.join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "true true true 10 true html public-id system-id true html");
    h.close(&mut e);

    let (mut e, mut h) = page("<p>body");
    assert_eq!(eval(&mut e, &mut h, "return document.doctype === null"), "true");
    h.close(&mut e);
}

#[test]
fn processing_instructions_preserve_their_target_and_character_data() {
    let (mut e, mut h) = page(TREE);
    let src = r"const pi = document.createProcessingInstruction('xml:\u{EFFFF}', '\uD800');
        const copy = pi.cloneNode();
        const identity = pi.isSameNode(pi) && !pi.isSameNode(copy);
        pi.appendData('!');
        return [pi instanceof ProcessingInstruction, pi instanceof CharacterData, pi.ownerDocument === document,
                pi.nodeType, pi.nodeName === pi.target, pi.target === 'xml:\u{EFFFF}',
                pi.data.charCodeAt(0), pi.data.charAt(1), copy.target === pi.target, identity].join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "true true true 7 true true 55296 ! true true");
    h.close(&mut e);
}

#[test]
fn processing_instructions_reject_invalid_targets_and_closing_delimiters() {
    let (mut e, mut h) = page(TREE);
    let src = r"return [['', ''], ['-a', ''], ['a\uD800', ''], ['\u{F0000}', ''], ['ok', '前?>後']].map(args => {
        try { document.createProcessingInstruction(...args); return 'no throw'; }
        catch (error) { return error.name; }
    }).join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "InvalidCharacterError InvalidCharacterError InvalidCharacterError InvalidCharacterError InvalidCharacterError");
    h.close(&mut e);
}

#[test]
fn the_constants_are_on_node_and_its_prototype() {
    let (mut e, mut h) = page(TREE);
    let names = "['DISCONNECTED','PRECEDING','FOLLOWING','CONTAINS','CONTAINED_BY','IMPLEMENTATION_SPECIFIC']";
    let src = format!("return {names}.map(n => Node['DOCUMENT_POSITION_' + n] + '/' + document.body['DOCUMENT_POSITION_' + n]).join(' ')");
    assert_eq!(eval(&mut e, &mut h, &src), "1/1 2/2 4/4 8/8 16/16 32/32");
    h.close(&mut e);
}

#[test]
fn ancestors_descendants_and_siblings() {
    let (mut e, mut h) = page(TREE);
    let src = "const $ = id => document.getElementById(id);
        const [a, b, c, d] = ['a', 'b', 'c', 'd'].map($);
        return [a.compareDocumentPosition(a), a.compareDocumentPosition(c), c.compareDocumentPosition(a),
                b.compareDocumentPosition(d), d.compareDocumentPosition(b), c.compareDocumentPosition(d),
                d.compareDocumentPosition(c), document.compareDocumentPosition(c)].join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "0 20 10 4 2 4 2 20");
    h.close(&mut e);
}

#[test]
fn nodes_in_different_trees_are_disconnected_and_ordered_one_way() {
    let (mut e, mut h) = page(TREE);
    let src = "const x = document.createElement('x'), y = document.createElement('y');
        y.appendChild(document.createTextNode('t'));
        const xy = x.compareDocumentPosition(y.firstChild), yx = y.firstChild.compareDocumentPosition(x);
        const flags = 0x21;
        return [xy & flags, yx & flags, (xy & 6) + (yx & 6), xy === x.compareDocumentPosition(y.firstChild),
                document.body.compareDocumentPosition(x) & flags].join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "33 33 6 true 33");
    h.close(&mut e);
}

#[test]
fn a_non_node_argument_throws_a_type_error() {
    let (mut e, mut h) = page(TREE);
    let src = "try { document.body.compareDocumentPosition({}); return 'no throw' } catch (x) { return x instanceof TypeError }";
    assert_eq!(eval(&mut e, &mut h, src), "true");
    h.close(&mut e);
}

/// An attribute stands at its element, after it and before its children;
/// two of one element are in the order of its attribute list.
#[test]
fn attributes_are_placed_at_their_element() {
    let (mut e, mut h) = page("<!doctype html><div id=a x=1 y=2><i></i></div>");
    let src = "const el = document.getElementById('a'), i = el.firstChild;
        const x = el.getAttributeNode('x'), y = el.getAttributeNode('y');
        return [x.compareDocumentPosition(x), x.compareDocumentPosition(y), y.compareDocumentPosition(x),
                el.compareDocumentPosition(x), x.compareDocumentPosition(el), x.compareDocumentPosition(i),
                i.compareDocumentPosition(x), document.compareDocumentPosition(x), x.compareDocumentPosition(document)].join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "0 36 34 20 10 4 2 20 10");
    h.close(&mut e);
}

#[test]
fn an_attribute_on_no_element_is_disconnected_and_ordered_one_way() {
    let (mut e, mut h) = page(TREE);
    let src = "const z = document.createAttribute('z'), w = document.createAttribute('w'), b = document.body;
        const bz = b.compareDocumentPosition(z), zb = z.compareDocumentPosition(b), zw = z.compareDocumentPosition(w), wz = w.compareDocumentPosition(z);
        let thrown = 'no throw';
        try { z.compareDocumentPosition({}); } catch (x) { thrown = x instanceof TypeError; }
        return [bz & 0x21, zb & 0x21, (bz & 6) + (zb & 6), zw & 0x21, (zw & 6) + (wz & 6), zw === z.compareDocumentPosition(w), thrown].join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "33 33 6 33 6 true true");
    h.close(&mut e);
}

#[test]
fn same_node_compares_identity_including_attributes() {
    let (mut e, mut h) = page(TREE);
    let src = "const el = document.getElementById('a'), attr = el.getAttributeNode('id');
        return [
            document.isSameNode(document), el.isSameNode(el), attr.isSameNode(attr),
            Node.prototype.isSameNode.call(attr, attr), el.isSameNode(el.cloneNode(true)),
            attr.isSameNode(attr.cloneNode()), attr.isSameNode(el), el.isSameNode(attr),
            el.isSameNode(null), attr.isSameNode(undefined)
        ].join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "true true true true false false false false false false");
    h.close(&mut e);
}

#[test]
fn same_node_requires_an_argument_and_a_node_receiver() {
    let (mut e, mut h) = page(TREE);
    let src = "const same = Node.prototype.isSameNode;
        function check(call) {
            try { call(); return false; } catch (x) { return x instanceof TypeError; }
        }
        return [check(() => document.isSameNode()), check(() => document.isSameNode({})),
            check(() => same.call({}, document))].join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "true true true");
    h.close(&mut e);
}
