//! The node interfaces beyond Element and Document: character data and
//! fragments, read and edited through their own members; collections.

use madcawl_js::Key;

use super::{Driver, Js};

pub fn character_data_is_edited_by_code_unit<E: Driver>() {
    let mut js = Js::<E>::new();
    let doc = js.doc();
    let s = js.str("h\u{e9}llo");
    let t = js.call(doc.get(), "createTextNode", &[s.get()]);
    assert_eq!(js.read(t.get(), "length"), "5");
    let tail = js.str(" \u{3042}");
    js.run(t.get(), "appendData", &[tail.get()]);
    let (one, two) = (E::number(1.0), E::number(2.0));
    js.run(t.get(), "deleteData", &[one, two]);
    assert_eq!(js.read(t.get(), "data"), "hlo \u{3042}");
    let r = js.call(t.get(), "substringData", &[E::number(9.0), one]);
    assert_eq!(js.threw(r), "IndexSizeError");
    let f = js.call(doc.get(), "createDocumentFragment", &[]);
    assert!(!E::is_thrown(f.get()));
    assert_eq!(js.read(f.get(), "nodeType"), "11");
    js.run(f.get(), "appendChild", &[t.get()]);
    let first = js.get(f.get(), "firstChild");
    assert!(first.get() == t.get());
    js.drop_all([first, f, tail, t, s, doc]);
    js.audit();
}

pub fn collections_are_live_and_child_lists_the_same_object<E: Driver>() {
    let mut js = Js::<E>::new();
    let sides = js.h.side_objects();
    read_collections(&mut js);
    super::trees::scrub();
    js.e.collect_all(&mut js.h);
    js.h.settle(&mut js.e);
    assert_eq!(js.h.side_objects(), sides, "dropped collections are freed");
    js.audit();
}

#[inline(never)]
fn read_collections<E: Driver>(js: &mut Js<E>) {
    let doc = js.doc();
    let div = js.element(doc.get(), "div");
    let (a, b) = (js.element(doc.get(), "span"), js.element(doc.get(), "i"));
    let t = js.str("x");
    let text = js.call(doc.get(), "createTextNode", &[t.get()]);
    for n in [&a, &text, &b] {
        js.run(div.get(), "appendChild", &[n.get()]);
    }
    let nodes = js.get(div.get(), "childNodes");
    let kids = js.get(div.get(), "children");
    let name = js.str("span");
    let spans = js.call(div.get(), "getElementsByTagName", &[name.get()]);
    assert_eq!((js.read(nodes.get(), "length"), js.read(kids.get(), "length"), js.read(spans.get(), "length")), ("3".into(), "2".into(), "1".into()));
    assert!(js.is(div.get(), "childNodes", nodes.get()), "the same NodeList each time");
    let second = js.e.get(&mut js.h, kids.get(), Key::Index(1));
    assert!(second.get() == b.get());
    let past = js.e.get(&mut js.h, nodes.get(), Key::Index(3));
    assert!(past.get() == E::undefined());
    let c = js.element(doc.get(), "span");
    js.run(div.get(), "appendChild", &[c.get()]);
    assert_eq!((js.read(nodes.get(), "length"), js.read(spans.get(), "length")), ("4".into(), "2".into()));
    let one = E::number(1.0);
    let found = js.call(spans.get(), "item", &[one]);
    assert!(found.get() == c.get());
    js.drop_all([found, past, second, c, spans, name, kids, nodes, text, t, b, a, div, doc]);
}

pub fn attributes_are_removed_and_toggled_with_their_id_and_classes<E: Driver>() {
    let mut js = Js::<E>::new();
    let doc = js.doc();
    let html = js.element(doc.get(), "html");
    js.run(doc.get(), "appendChild", &[html.get()]);
    let (id, one, hidden, x) = (js.str("id"), js.str("one"), js.str("HIDDEN"), js.str("x"));
    js.run(html.get(), "setAttribute", &[id.get(), one.get()]);
    js.set(html.get(), "className", x.get());
    let xs = js.call(doc.get(), "getElementsByClassName", &[x.get()]);
    let found = js.call(doc.get(), "getElementById", &[one.get()]);
    assert!(found.get() == html.get());
    let on = js.call(html.get(), "toggleAttribute", &[hidden.get()]);
    assert_eq!((js.e.to_boolean(on.get()), js.read(xs.get(), "length")), (true, "1".into()));
    let upper = js.str("ID");
    js.run(html.get(), "removeAttribute", &[upper.get()]);
    let gone = js.call(doc.get(), "getElementById", &[one.get()]);
    assert!(gone.get() == E::null(), "the id went with its attribute");
    let empty = js.str("");
    js.set(html.get(), "className", empty.get());
    let kept = js.call(html.get(), "toggleAttribute", &[hidden.get(), E::boolean(true)]);
    let off = js.call(html.get(), "toggleAttribute", &[hidden.get()]);
    let any = js.call(html.get(), "hasAttributes", &[]);
    assert_eq!(
        (js.e.to_boolean(kept.get()), js.e.to_boolean(off.get()), js.e.to_boolean(any.get()), js.read(xs.get(), "length")),
        (true, false, true, "0".into()),
        "class is still there, empty"
    );
    js.drop_all([any, off, kept, empty, gone, upper, on, found, xs, x, hidden, one, id, html, doc]);
    js.audit();
    let Js { mut e, h } = js;
    h.close(&mut e);
}

/// `cloneNode` copies a node, deep or not, into no tree; `isEqualNode`
/// compares nodes and attributes; a dropped copy is freed.
pub fn clone_node_copies_and_is_equal_node_compares<E: Driver>() {
    let mut js = Js::<E>::parsed("<div id=a title=t><p>x</p><!--c--></div>");
    let doc = js.doc();
    let sel = js.str("div");
    let div = js.call(doc.get(), "querySelector", &[sel.get()]);
    super::trees::scrub();
    js.e.collect_all(&mut js.h);
    let nodes = js.h.dom.node_count();
    clone_and_compare(&mut js, doc.get(), div.get());
    super::trees::scrub();
    js.e.collect_all(&mut js.h);
    assert_eq!(js.h.dom.node_count(), nodes, "the copies are freed");
    js.audit();
    js.drop_all([div, sel, doc]);
    let Js { mut e, h } = js;
    h.close(&mut e);
}

#[inline(never)]
fn clone_and_compare<E: Driver>(js: &mut Js<E>, doc: E::Value, div: E::Value) {
    let deep = js.call(div, "cloneNode", &[E::boolean(true)]);
    assert_eq!(js.read(deep.get(), "parentNode"), "null");
    assert_eq!(js.read(deep.get(), "id"), "a");
    assert!(deep.get() != div);
    let equal = js.call(div, "isEqualNode", &[deep.get()]);
    assert_eq!(js.e.as_boolean(equal.get()), Some(true));
    let shallow = js.call(div, "cloneNode", &[]);
    assert_eq!(js.read(shallow.get(), "firstChild"), "null", "not deep by default");
    let unequal = js.call(div, "isEqualNode", &[shallow.get()]);
    assert_eq!(js.e.as_boolean(unequal.get()), Some(false));
    let null = js.call(div, "isEqualNode", &[E::null()]);
    assert_eq!(js.e.as_boolean(null.get()), Some(false));
    let r = js.call(div, "isEqualNode", &[E::number(1.0)]);
    assert_eq!(js.threw(r), "TypeError");
    let r = js.call(doc, "cloneNode", &[]);
    assert_eq!(js.threw(r), "NotSupportedError");
    let title = js.str("title");
    let attr = js.call(div, "getAttributeNode", &[title.get()]);
    let copy = js.call(attr.get(), "cloneNode", &[]);
    assert_eq!((js.read(copy.get(), "value"), js.read(copy.get(), "ownerElement")), ("t".into(), "null".into()));
    let same = js.call(attr.get(), "isEqualNode", &[copy.get()]);
    assert_eq!(js.e.as_boolean(same.get()), Some(true));
    let node_attr = js.call(div, "isEqualNode", &[copy.get()]);
    assert_eq!(js.e.as_boolean(node_attr.get()), Some(false), "a node is no attribute");
    js.drop_all([node_attr, same, copy, attr, title, null, unequal, shallow, equal, deep]);
}
