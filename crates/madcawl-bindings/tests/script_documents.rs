//! The cycle collector over documents script made: their template
//! contents owner document lives by counts as they do, so a cycle
//! through it is freed.

mod support;

use support::{Js, V};

/// A listener on `target` that closes over `captured`; the closure is
/// returned with the test's count.
fn listen(js: &mut Js, target: &V, captured: &V) -> V {
    let log = js.object();
    let c = js.retain(captured.get());
    let f = js.closure(vec![log, c]);
    let x = js.str("x");
    js.run(target.get(), "addEventListener", &[x.get(), f.get()]);
    js.drop(x);
    f
}

#[test]
fn a_made_document_held_through_its_template_contents_owner_is_freed() {
    let mut js = Js::new();
    let doc = js.doc();
    let implementation = js.get(doc.get(), "implementation");
    js.drop(doc);
    let base = js.h.dom.node_count();
    let made = js.call(implementation.get(), "createHTMLDocument", &[]);
    js.drop(implementation);
    let name = js.str("template");
    let template = js.call(made.get(), "createElement", &[name.get()]);
    js.drop(name);
    // nothing bound reaches template contents yet: wrap their owner here
    let t = js.node(template.get());
    let contents = js.h.dom.contents(t).expect("template contents");
    let inert = js.h.dom.owner_document(contents);
    let inert = js.wrap(inert);
    assert!(js.h.dom.is_inert_document(js.node(inert.get())));
    // the owner's preserved wrapper holds the template, and its
    // listener the made document: both cycles run through the owner
    js.set(inert.get(), "kept", template.get());
    let f = listen(&mut js, &inert, &made);
    for v in [f, template, made, inert] {
        js.drop(v);
    }
    js.collect();
    assert_eq!(js.h.dom.node_count(), base, "the made document, its template and the owner are freed");
    js.audit();
}
