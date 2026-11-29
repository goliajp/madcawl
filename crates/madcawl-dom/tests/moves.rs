//! Moving a subtree within the same document costs about the same however big
//! the subtree is: its in-document bits do not change, so they are not
//! rewritten.

use std::time::{Duration, Instant};

use madcawl_dom::{Dom, NodeId};
use madcawl_html::{Attrs, Namespace, TreeSink, atom};

fn setup(size: usize) -> (Dom, NodeId, NodeId, NodeId) {
    let mut dom = Dom::new();
    let doc = dom.document();
    let body = dom.create_element(Namespace::Html, atom!("body"), Attrs::empty());
    dom.append(doc, body);
    let (a, b) = (
        dom.create_element(Namespace::Html, atom!("div"), Attrs::empty()),
        dom.create_element(Namespace::Html, atom!("div"), Attrs::empty()),
    );
    dom.append(body, a);
    dom.append(body, b);
    let moved = dom.create_element(Namespace::Html, atom!("section"), Attrs::empty());
    dom.append(a, moved);
    for _ in 0..size {
        let x = dom.create_element(Namespace::Html, atom!("span"), Attrs::empty());
        dom.append(moved, x);
    }
    (dom, a, b, moved)
}

fn fastest(size: usize) -> Duration {
    let (mut dom, a, b, moved) = setup(size);
    (0..5)
        .map(|_| {
            let t = Instant::now();
            for i in 0..2_000 {
                dom.append(if i % 2 == 0 { b } else { a }, moved);
            }
            t.elapsed()
        })
        .min()
        .unwrap()
}

#[test]
fn moving_a_subtree_within_the_document_does_not_walk_it() {
    let (small, large) = (fastest(0), fastest(4_000));
    let r = large.as_secs_f64() / small.as_secs_f64();
    println!("2000 moves: 1 node {small:?}, 4001 nodes {large:?}, ratio {r:.2}");
    assert!(r < 3.0, "moves cost grows with the subtree: {r:.2}");
}

#[test]
fn a_watched_node_counts_each_time_it_leaves_the_document() {
    let (mut dom, a, b, moved) = setup(1);
    let inner = dom.first_child(moved).unwrap();
    assert_eq!(dom.times_left(inner), 0);
    dom.append(b, moved);
    assert_eq!(dom.times_left(inner), 1, "a move takes it out and puts it back");
    let loose = dom.create_element(Namespace::Html, atom!("div"), Attrs::empty());
    dom.append(loose, moved);
    dom.append(a, loose);
    assert_eq!(dom.times_left(inner), 2, "leaving into a detached tree counts once, and coming back none");
    let v = dom.text_version();
    dom.insert_text(inner, None, b"x");
    assert_eq!(dom.text_version(), v, "a new text node is no text change");
    dom.insert_text(inner, None, b"y");
    assert_eq!(dom.text_version(), v + 1, "text added to a text node is");
    dom.remove(loose);
    assert_eq!(dom.times_left(inner), 3);
}

/// 20000 insertions and removals of a node in the document, with
/// `watched` nodes elsewhere watched for leaving it.
fn churn(watched: usize) -> Duration {
    let (mut dom, _, b, moved) = setup(0);
    for _ in 0..watched {
        let x = dom.create_element(Namespace::Html, atom!("style"), Attrs::empty());
        dom.append(moved, x);
        dom.times_left(x);
    }
    let x = dom.create_element(Namespace::Html, atom!("p"), Attrs::empty());
    (0..5)
        .map(|_| {
            let t = Instant::now();
            for _ in 0..10_000 {
                dom.append(b, x);
                dom.remove(x);
            }
            t.elapsed()
        })
        .min()
        .unwrap()
}

#[test]
fn removals_away_from_watched_nodes_cost_the_same_however_many_are_watched() {
    let (none, many) = (churn(0), churn(5_000));
    let r = many.as_secs_f64() / none.as_secs_f64();
    println!("20000 changes: 0 watched {none:?}, 5000 watched {many:?}, ratio {r:.2}");
    assert!(r < 3.0, "a removal walks the watched nodes: {r:.2}");
}

#[test]
fn a_mark_taken_off_leaves_every_marked_node_with_marked_ancestors() {
    let (mut dom, a, _, _) = setup(0);
    let c = dom.create_element(Namespace::Html, atom!("div"), Attrs::empty());
    let d = dom.create_element(Namespace::Html, atom!("div"), Attrs::empty());
    let w = dom.create_element(Namespace::Html, atom!("style"), Attrs::empty());
    dom.append(a, c);
    dom.append(c, d);
    dom.append(d, w);
    dom.times_left(w);
    dom.remove(w);
    dom.remove(c);
    dom.append(a, c);
    let x = dom.create_element(Namespace::Html, atom!("style"), Attrs::empty());
    dom.append(d, x);
    assert_eq!(dom.times_left(x), 0);
    dom.remove(c);
    assert_eq!(dom.times_left(x), 1, "leaving with an ancestor whose mark was taken off is counted");
}
