//! Cloning a node and comparing two for equality, as `cloneNode` and
//! `isEqualNode` do.

use madcawl_dom::{Dom, Limits, NodeId, NodeKind};
use madcawl_html::{Options, Step, Tokenizer, TreeBuilder, atom};

fn parse(dom: Dom, input: &str) -> Dom {
    let mut tok = Tokenizer::new();
    let mut b = TreeBuilder::new(dom, Options::default());
    tok.feed(input.as_bytes());
    tok.end();
    assert_eq!(tok.run(&mut b), Step::Done);
    b.into_sink()
}

fn find(dom: &Dom, name: madcawl_str::Atom) -> NodeId {
    dom.descendants(dom.document())
        .find(|&n| dom.local_name(n) == Some(name))
        .expect("the element")
}

#[test]
fn a_deep_clone_is_equal_to_its_node_and_in_no_tree() {
    let mut dom = parse(
        Dom::new(),
        "<!DOCTYPE html><div id=a class='b c' title=t><p>x<!--c--></p><template><i>t</i></template></div>",
    );
    let div = find(&dom, atom!("div"));
    let copy = dom.clone_node(div, true).expect("room for the copy");
    assert_eq!(dom.parent(copy), None);
    assert_eq!(dom.owner_document(copy), dom.document());
    assert!(dom.is_equal_node(div, copy));
    assert!(dom.is_equal_node(copy, div));
    assert_eq!(dom.element_id(copy), dom.element_id(div));
    let template = dom.children(copy).nth(1).expect("the template's copy");
    let contents = dom.contents(template).expect("a template has contents");
    assert_eq!(dom.children(contents).count(), 1, "a template's contents are copied with it");
    let p = dom.first_child(copy).unwrap();
    let x = dom.first_child(p).unwrap();
    dom.set_text(x, madcawl_str::DomString::from_wtf8(b"y"));
    assert!(!dom.is_equal_node(div, copy), "the data differs");
    let doctype = dom.first_child(dom.document()).unwrap();
    assert_eq!(dom.kind(doctype), NodeKind::Doctype);
    let d2 = dom.clone_node(doctype, false).unwrap();
    assert!(dom.is_equal_node(doctype, d2));
    assert!(!dom.is_equal_node(doctype, div));
    assert_eq!(dom.clone_node(dom.document(), true), None, "a document is not copied here");
    assert_eq!(dom.reclaim(), 9, "the copy, its template's contents and the doctype's copy");
    let a = dom.audit();
    assert_eq!((a.mismatches(), a.detached), (0, 0), "{a:?}");
}

#[test]
fn a_shallow_clone_has_no_children_and_attributes_in_any_order_are_equal() {
    let mut dom = parse(Dom::new(), "<p a=1 b=2>x</p><p b=2 a=1>x</p><p b=2 a=1 c=3>x</p>");
    let ps: Vec<NodeId> = dom.descendants(dom.document()).filter(|&n| dom.local_name(n) == Some(atom!("p"))).collect();
    assert!(dom.is_equal_node(ps[0], ps[1]));
    assert!(!dom.is_equal_node(ps[0], ps[2]));
    let shallow = dom.clone_node(ps[0], false).unwrap();
    assert_eq!(dom.first_child(shallow), None);
    assert!(!dom.is_equal_node(ps[0], shallow), "the children differ");
    assert_eq!(dom.reclaim(), 1);
}

#[test]
fn a_clone_the_node_limit_stops_is_none_and_leaves_no_nodes() {
    let limits = Limits { nodes: 1300 + madcawl_dom::HEADROOM, ..Limits::default() };
    let mut dom = parse(Dom::with_limits(limits), &format!("<ul>{}</ul>", "<li>x</li>".repeat(600)));
    let ul = find(&dom, atom!("ul"));
    let before = dom.node_count();
    assert!(!dom.parser_stopped());
    assert_eq!(dom.clone_node(ul, true), None, "1201 more nodes do not fit");
    assert!(dom.reclaim() > 0);
    assert_eq!(dom.node_count(), before, "the part made is freed");
    assert!(dom.refused() != Some(madcawl_dom::Refused::Bytes), "the clone's refusal is not kept as the DOM's");
    assert!(dom.clone_node(dom.first_child(ul).unwrap(), true).is_some(), "a smaller one fits");
}
