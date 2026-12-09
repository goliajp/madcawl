//! Images that loaded, sized from their natural size and ratio by their attributes and CSS; images that did
//! not load laid out as before.

mod common;

use std::collections::HashMap;

use common::*;
use madcawl_layout::{Au, Layout};

const PAGE: &str = "<!doctype html><body style='margin:0;font:16px Helvetica'><div style='width:200px'>\
    <img id=nat style=display:block>\
    <img id=w style='display:block;width:80px'>\
    <img id=h style='display:block;height:10px'>\
    <img id=max style='display:block;max-width:20px'>\
    <img id=attr width=100 style=display:block>\
    <img id=both width=100 height=30 style=display:block>\
    <img id=pct style='display:block;width:50%'>\
    <img id=edges style='display:block;padding:5px;border:2px solid'>\
    <img id=inline>\
    <img id=broken alt='' width=30 height=20 style=display:block>\
    </div>";

#[test]
fn loaded_images_take_their_natural_size() {
    let dom = parse(PAGE);
    let st = style(&dom);
    let loaded = [
        "nat", "w", "h", "max", "attr", "both", "pct", "edges", "inline",
    ];
    let sizes: HashMap<_, _> = loaded
        .iter()
        .map(|id| (by_id(&dom, id), (40, 20)))
        .collect();
    let mut l = Layout::new(&dom, &st, 800.0, 600.0).with_images(sizes);
    let size = |l: &mut Layout, id| {
        let r = rect(l, &dom, id);
        (r[2], r[3])
    };
    for (id, want) in [
        ("nat", (40.0, 20.0)),
        ("w", (80.0, 40.0)),
        ("h", (20.0, 10.0)),
        ("max", (20.0, 10.0)),
        ("attr", (100.0, 50.0)),
        ("both", (100.0, 30.0)),
        ("pct", (100.0, 50.0)),
        ("edges", (54.0, 34.0)),
        ("inline", (40.0, 20.0)),
    ] {
        assert_eq!(size(&mut l, id), want, "#{id}");
    }
    let px = |v: i32| Au::from_px(v as f32);
    assert_eq!(l.content_inset(by_id(&dom, "edges")), Some([px(7); 4]));
    assert_eq!(l.content_inset(by_id(&dom, "nat")), Some([px(0); 4]));
    assert_eq!(l.content_inset(by_id(&dom, "broken")), None);

    // one that did not load is laid out as with no images at all
    let mut none = Layout::new(&dom, &st, 800.0, 600.0);
    assert_eq!(
        rect(&mut l, &dom, "broken")[2..],
        rect(&mut none, &dom, "broken")[2..]
    );
    assert_eq!(size(&mut none, "broken"), (30.0, 20.0));
}
