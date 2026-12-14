//! A document's DOMImplementation on JavaScriptCore: one object per
//! document, document type nodes of that document, the documents it
//! makes, and those documents freed once script lets go of them.

use madcawl_bindings::DomHost;
use madcawl_dom::Dom;
use madcawl_js::{Deadline, Engine, ScriptOrigin, Step};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

fn page(html: &str) -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    assert!(h.set_url("https://a.test/"));
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, html.as_bytes());
    (e, h)
}

/// The result of the function body `src` as a string.
fn eval(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let url = DomString::from_wtf8(b"implementation");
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

fn collect_everything(e: &mut Jsc, h: &mut DomHost<Jsc>) {
    for _ in 0..3 {
        scrub();
        e.collect_now();
        while h.collect(e, Deadline::Work(u32::MAX)) != Step::Done {}
    }
}

/// Overwrite the stack below the caller, so no stale value there keeps
/// a dropped wrapper alive through the conservative stack scan.
#[inline(never)]
fn scrub() {
    let pad = [0u8; 512 * 1024];
    std::hint::black_box(&pad);
}

const ERROR_NAME: &str = "function name(f) { try { f(); return 'none'; } catch (x) { return x.name; } }";

#[test]
fn the_implementation_is_one_object_that_makes_doctypes_of_its_document() {
    let (mut e, mut h) = page("<!doctype html><p>x");
    let src = format!(
        "{ERROR_NAME}
        const i = document.implementation;
        const t = i.createDocumentType('svg:svg', 'pub', 'sys');
        return [i === document.implementation, i instanceof DOMImplementation, i.hasFeature(), i.hasFeature('x', '9'),
                t instanceof DocumentType, t.name, t.nodeName, t.publicId, t.systemId, t.ownerDocument === document,
                t.parentNode === null, i.createDocumentType('', '', '').name === '',
                i.createDocumentType('a', 'p>', 'q\"').publicId,
                name(() => i.createDocumentType('a b', '', '')), name(() => i.createDocumentType('edi:>', '', '')),
                name(() => i.createDocumentType('a\\0', '', '')), name(() => i.createDocumentType('a', '')),
                name(() => DOMImplementation.prototype.hasFeature.call(document)), name(() => new DOMImplementation())].join(' ')"
    );
    assert_eq!(
        eval(&mut e, &mut h, &src),
        "true true true true true svg:svg svg:svg pub sys true true true p> \
         InvalidCharacterError InvalidCharacterError InvalidCharacterError TypeError TypeError TypeError"
    );
    assert_eq!(h.dom.audit().mismatches(), 0);
    h.close(&mut e);
}

#[test]
fn create_html_document_builds_a_document_of_its_own() {
    let (mut e, mut h) = page("<!doctype html><p>x");
    let src = "const d = document.implementation.createHTMLDocument('a  b');
        const html = d.documentElement, head = html.firstChild, title = head.firstChild;
        return [d instanceof Document, d instanceof XMLDocument, d.contentType, d.compatMode, d.location === null,
                d.childNodes.length, d.doctype.name, d.doctype.publicId === '', d.doctype.ownerDocument === d,
                d.firstChild === d.doctype, html instanceof HTMLHtmlElement, html.childNodes.length, head instanceof HTMLHeadElement,
                title.localName, title.firstChild.data, title.ownerDocument === d, html.lastChild instanceof HTMLBodyElement,
                d.body === html.lastChild, d.title, d.createElement('DIV').localName, d.implementation === d.implementation,
                d.implementation !== document.implementation, d.implementation.createDocumentType('x', '', '').ownerDocument === d,
                d.documentElement.isConnected].join(' ')";
    assert_eq!(
        eval(&mut e, &mut h, src),
        "true false text/html CSS1Compat true 2 html true true true true 2 true title a  b true true true a b div true true true true"
    );
    let src = "const a = document.implementation.createHTMLDocument(), b = document.implementation.createHTMLDocument(undefined),
        c = document.implementation.createHTMLDocument(null);
        return [a.head.childNodes.length, b.head.childNodes.length, c.title, a.title === ''].join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "0 0 null true");
    assert_eq!(h.dom.audit().mismatches(), 0);
    h.close(&mut e);
}

#[test]
fn nodes_moved_between_documents_change_their_node_document() {
    let (mut e, mut h) = page("<!doctype html><p>x");
    let src = "const d = document.implementation.createHTMLDocument('t');
        const p = document.createElement('p'), i = p.appendChild(document.createElement('i'));
        d.body.appendChild(p);
        const r = [p.ownerDocument === d, i.ownerDocument === d, p.isConnected, d.body.contains(i)];
        document.body.appendChild(p);
        r.push(p.ownerDocument === document, i.ownerDocument === document, d.body.childNodes.length);
        return r.join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "true true true true true true 0");
    assert_eq!(h.dom.audit().mismatches(), 0);
    h.close(&mut e);
}

#[test]
fn create_document_makes_an_xml_document_with_a_doctype_and_an_element() {
    let (mut e, mut h) = page("<!doctype html><p>x");
    let src = "const svg = 'http://www.w3.org/2000/svg', xhtml = 'http://www.w3.org/1999/xhtml';
        const i = document.implementation, t = i.createDocumentType('svg', '', '');
        const x = i.createDocument(svg, 'svg', t);
        return [Object.getPrototypeOf(x) === XMLDocument.prototype, x instanceof Document, x.contentType, x.childNodes.length,
                x.doctype === t, t.ownerDocument === x, x.firstChild === t, x.documentElement.tagName,
                x.documentElement.localName, x.documentElement.ownerDocument === x, x.compatMode, x.location === null,
                i.createDocument(xhtml, 'html').contentType, i.createDocument(null, '').contentType,
                i.createDocument(null, null).childNodes.length, i.createDocument(undefined, '', undefined).doctype === null,
                i.createDocument(xhtml, '').createElement('DIV').localName, i.createDocument(svg, '').implementation.hasFeature()].join(' ')";
    assert_eq!(
        eval(&mut e, &mut h, src),
        "true true image/svg+xml 2 true true true svg svg true CSS1Compat true \
         application/xhtml+xml application/xml 0 true DIV true"
    );
    let src = format!(
        "{ERROR_NAME}
        const i = document.implementation, t = i.createDocumentType('a', '', '');
        const first = i.createDocument(null, '', t), second = i.createDocument(null, '', t);
        const old = document.doctype, taken = i.createDocument(null, '', old);
        return [first.doctype === null, second.doctype === t, t.ownerDocument === second, document.doctype === null, taken.doctype === old,
                name(() => i.createDocument(null, 'a b')), name(() => i.createDocument(null, null, false)),
                name(() => i.createDocument()), name(() => i.createDocument('')),
                name(() => i.createDocument(null, '', document.createElement('p'))),
                i.createDocument(null, '').createElement('P').tagName, i.createDocument('urn:x', 'a:b').documentElement.namespaceURI].join(' ')"
    );
    assert_eq!(
        eval(&mut e, &mut h, &src),
        "true true true true true InvalidCharacterError TypeError TypeError TypeError TypeError P urn:x"
    );
    assert_eq!(h.dom.audit().mismatches(), 0);
    h.close(&mut e);
}

#[test]
fn made_documents_are_freed_once_script_lets_go_and_kept_ones_live() {
    let (mut e, mut h) = page("<!doctype html><p>x");
    let (nodes, sides) = (h.dom.node_count(), h.side_objects());
    let src = "window.kept = document.implementation.createHTMLDocument('kept');
        kept.body.appendChild(kept.createElement('p')).id = 'k';
        window.saved = document.implementation.createHTMLDocument('gone').implementation;
        return 'ok'";
    assert_eq!(eval(&mut e, &mut h, src), "ok");
    // the kept document: itself, doctype, html, head, title, text, body, p;
    // the one the saved implementation holds: the same but p; that
    // implementation and the page document's own, which lives with it
    let kept = (15, 2);
    for batch in 0..4 {
        let src = "const svg = 'http://www.w3.org/2000/svg';
            for (let i = 0; i < 100; i++) {
              const d = document.implementation.createHTMLDocument('t' + i);
              d.body.appendChild(d.createElement('div')).appendChild(document.createElement('i'));
              d.implementation.createDocumentType('x', '', '');
              const x = d.implementation.createDocument(svg, 'svg', d.implementation.createDocumentType('svg', '', ''));
              x.documentElement.appendChild(x.createElementNS(svg, 'g'));
              x.implementation;
            }
            return 'ok'";
        assert_eq!(eval(&mut e, &mut h, src), "ok");
        collect_everything(&mut e, &mut h);
        let left = (h.dom.node_count() - nodes, h.side_objects() - sides);
        assert_eq!(left, kept, "(nodes, side objects) left after batch {batch}");
        assert_eq!(h.dom.audit().mismatches(), 0);
    }
    let src = "return [kept.title, kept.getElementById('k').ownerDocument === kept, saved.createHTMLDocument('z').title].join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "kept true z");
    assert_eq!(eval(&mut e, &mut h, "kept = saved = null; return 'ok'"), "ok");
    collect_everything(&mut e, &mut h);
    let left = (h.dom.node_count() - nodes, h.side_objects() - sides);
    assert_eq!(left, (0, 1), "only the page document's implementation is left once script lets go");
    assert_eq!(h.dom.audit().mismatches(), 0);
    h.close(&mut e);
}

#[test]
fn html_case_rules_hold_only_in_an_html_document() {
    let (mut e, mut h) = page("<!doctype html><p>x");
    let src = "const xhtml = 'http://www.w3.org/1999/xhtml';
        const x = document.implementation.createDocument(xhtml, 'html'), el = x.documentElement;
        el.setAttribute('FOO', 'a');
        el.setAttribute('foo', 'b');
        const names = Object.getOwnPropertyNames(el.attributes).filter(k => isNaN(k)).join();
        const r = [el.tagName, el.nodeName, el.getAttributeNames().join(), el.getAttribute('FOO'), String(el.getAttribute('Foo')),
                   el.hasAttribute('foo'), names, x.createAttribute('FOO').name, x.getElementsByTagName('HTML').length,
                   x.getElementsByTagName('html').length];
        el.removeAttribute('FOO');
        r.push(el.getAttributeNames().join());
        const d = document.implementation.createHTMLDocument(), hel = d.documentElement;
        hel.setAttribute('FOO', 'a');
        r.push(hel.tagName, hel.getAttributeNames().join(), hel.getAttribute('Foo'), d.createAttribute('FOO').name,
               d.getElementsByTagName('HTML').length, document.createAttribute('BAR').name);
        return r.join(' ')";
    assert_eq!(eval(&mut e, &mut h, src), "html html FOO,foo a null true FOO,foo FOO 0 1 foo HTML foo a foo 1 bar");
    assert_eq!(h.dom.audit().mismatches(), 0);
    h.close(&mut e);
}

#[test]
fn node_value_is_the_data_of_character_data_and_an_attrs_value() {
    let (mut e, mut h) = page("<!doctype html><p id=a>x");
    let src = "const p = document.getElementById('a'), t = p.firstChild, c = document.createComment('c');
        const pi = document.createProcessingInstruction('t', 'd'), f = document.createDocumentFragment();
        const a = p.getAttributeNode('id'), x = document.implementation.createDocument('http://www.w3.org/1999/xhtml', 'html');
        const nodes = [document, document.doctype, p, f, x, x.documentElement];
        const r = [nodes.map(n => n.nodeValue === null).join(), t.nodeValue, c.nodeValue, pi.nodeValue, a.nodeValue];
        for (const n of nodes) n.nodeValue = 'v';
        r.push(nodes.map(n => n.nodeValue === null).join(), p.textContent, p.childNodes.length, x.childNodes.length);
        t.nodeValue = 'y'; c.nodeValue = null; pi.nodeValue = 'e'; a.nodeValue = 'b';
        r.push(t.data, JSON.stringify(c.data), pi.data, p.id, a.value, a.nodeValue);
        a.nodeValue = null;
        r.push(JSON.stringify(p.getAttribute('id')), 'nodeValue' in Node.prototype, 'nodeValue' in Attr.prototype);
        return r.join(' ')";
    assert_eq!(
        eval(&mut e, &mut h, src),
        "true,true,true,true,true,true x c d a true,true,true,true,true,true x 1 1 y \"\" e b b b \"\" true true"
    );
    assert_eq!(h.dom.audit().mismatches(), 0);
    h.close(&mut e);
}
