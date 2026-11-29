//! ParentNode's `append` and `prepend` on JavaScriptCore: nodes and
//! strings, on elements, documents and fragments.

use madcawl_bindings::DomHost;
use madcawl_dom::Dom;
use madcawl_js::{Deadline, Engine, ScriptOrigin, Step};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

struct Page {
    e: Jsc,
    h: DomHost<Jsc>,
}

impl Page {
    fn new() -> Page {
        let mut e = Jsc::new();
        let mut h = DomHost::new(&mut e, Dom::new());
        h.install_window(&mut e);
        h.parse_document(&mut e, b"<!doctype html><body><p id=p><b>b</b></p>");
        Page { e, h }
    }

    fn eval(&mut self, src: &str) -> String {
        let url = DomString::from_wtf8(b"test");
        let realm = self.h.realm;
        let r = self.e.evaluate(&mut self.h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
        assert!(!Jsc::is_thrown(r.get()), "{src} threw");
        let s = self.e.to_string(&mut self.h, r.get()).expect("a string");
        self.e.release(r);
        self.h.settle(&mut self.e);
        let mut b = Vec::new();
        s.write_wtf8(&mut b);
        String::from_utf8(b).unwrap()
    }

    /// A full collection, then the host's cycle collection to its end.
    fn collect(&mut self) {
        scrub();
        self.e.collect_now();
        while self.h.collect(&mut self.e, Deadline::Work(u32::MAX)) != Step::Done {}
        self.h.settle(&mut self.e);
    }

    fn close(self) {
        let Page { mut e, h } = self;
        h.close(&mut e);
    }
}

#[inline(never)]
fn scrub() {
    let pad = [0u8; 512 * 1024];
    std::hint::black_box(&pad);
}

#[test]
fn append_and_prepend_insert_nodes_and_strings_in_order() {
    let mut p = Page::new();
    let src = "var p = document.getElementById('p'); var i = document.createElement('i');
               p.append('x', i, 1); p.prepend('a', document.createElement('u'));
               p.innerHTML + '|' + p.childNodes.length + '|' + (i.parentNode === p)";
    assert_eq!(p.eval(src), "a<u></u><b>b</b>x<i></i>1|6|true");
    assert_eq!(p.eval("p.append(); p.prepend(); p.childNodes.length"), "6");
    assert_eq!(p.eval("document.body.append('t'); document.body.lastChild.nodeType + document.body.lastChild.data"), "3t");
    assert_eq!(p.eval("p.prepend(i); p.firstChild === i"), "true");
    p.close();
}

#[test]
fn append_on_a_fragment_and_a_document_and_its_errors() {
    let mut p = Page::new();
    let src = "var f = document.createDocumentFragment(); f.append('a', document.createElement('s')); f.prepend('z');
               [f.childNodes.length, f.firstChild.data, f.lastChild.localName].join()";
    assert_eq!(p.eval(src), "3,z,s");
    let err = "(function (f) { try { f(); return 'no exception' } catch (x) { return x.name } })";
    assert_eq!(p.eval(&format!("{err}(() => document.append('x'))")), "HierarchyRequestError");
    assert_eq!(p.eval(&format!("{err}(() => document.append(document.createElement('div')))")), "HierarchyRequestError");
    assert_eq!(p.eval(&format!("{err}(() => document.body.append(document.body))")), "HierarchyRequestError");
    assert_eq!(p.eval(&format!("{err}(() => document.body.append(document.createAttribute('a')))")), "HierarchyRequestError");
    assert_eq!(p.eval("document.body.childNodes.length"), "1");
    p.close();
}

/// A document keeps one doctype, then one element: a node already in
/// it counts as one of its children.
#[test]
fn a_document_takes_its_doctype_before_its_one_element() {
    let mut p = Page::new();
    let err = "(function (f) { try { f(); return 'ok' } catch (x) { return x.name } })";
    let cases = [
        "() => document.appendChild(document.documentElement)",
        "() => document.insertBefore(document.firstChild, null)",
        "() => document.insertBefore(document.createElement('x'), document.firstChild)",
    ];
    for c in cases {
        assert_eq!(p.eval(&format!("{err}({c})")), "HierarchyRequestError", "{c}");
    }
    let src = format!("var dt = document.firstChild, de = document.documentElement; document.removeChild(de);
        var r = [{err}(() => document.insertBefore(de, dt)), {err}(() => document.prepend(de))];
        var c = document.insertBefore(document.createComment('c'), dt);
        r.push({err}(() => document.insertBefore(de, c)));
        var f = document.createDocumentFragment(); f.appendChild(de);
        r.push({err}(() => document.insertBefore(f, dt)), {err}(() => document.appendChild(f)));
        document.removeChild(dt);
        r.push({err}(() => document.appendChild(dt)), {err}(() => document.insertBefore(dt, c)));
        r.push(document.childNodes.length, document.firstChild === dt, document.lastChild === de);
        r.join()");
    let want = "HierarchyRequestError,HierarchyRequestError,HierarchyRequestError,HierarchyRequestError,ok,HierarchyRequestError,ok,3,true,true";
    assert_eq!(p.eval(&src), want);
    p.close();
}

#[test]
fn append_reads_strings_with_tostring_and_converts_every_argument_first() {
    let mut p = Page::new();
    let src = "var p = document.getElementById('p'); var n = 0;
               p.append({ toString() { n++; return 'o' } }, null, undefined);
               [p.textContent, n].join()";
    assert_eq!(p.eval(src), "bonullundefined,1");
    let err = "try { p.append(document.createElement('q'), { toString() { throw new RangeError('x') } }) } catch (x) { x.name }";
    assert_eq!(p.eval(err), "RangeError");
    assert_eq!(p.eval("p.getElementsByTagName('q').length"), "0");
    p.close();
}

#[test]
fn the_fragment_append_makes_is_freed() {
    let mut p = Page::new();
    p.eval("var p = document.getElementById('p'); 0");
    p.collect();
    let before = p.h.dom.node_count();
    p.eval("for (let i = 0; i < 50; i++) p.append('a', 'b'); 0");
    assert_eq!(p.h.dom.node_count(), before + 100, "the text nodes, not the fragments");
    p.eval("p.textContent = ''; 0");
    p.collect();
    assert_eq!(p.h.dom.node_count(), before - 2, "and the b element and its text");
    assert_eq!(p.h.dom.audit().mismatches(), 0);
    p.close();
}

#[test]
fn a_fragment_of_text_whose_insertion_is_refused_is_freed() {
    let mut p = Page::new();
    p.collect();
    let before = p.h.dom.node_count();
    let src = "var r = []; for (let i = 0; i < 50; i++) { try { document.append('a', 'b') } catch (x) { r.push(x.name) } }
               [r.length, r[0], document.childNodes.length].join()";
    assert_eq!(p.eval(src), "50,HierarchyRequestError,2", "a document takes no text, also from a fragment");
    p.collect();
    assert_eq!(p.h.dom.node_count(), before, "the fragment and its text nodes");
    assert_eq!(p.h.dom.audit().mismatches(), 0);
    p.close();
}
