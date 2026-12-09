//! Loaded images in the display list, referring to its image table, and drawn by the raster at their
//! pixels; images that did not load are listed as before.

mod common;

use std::sync::Arc;

use common::*;
use madcawl_dom::{Dom, NodeKind};
use madcawl_paint::image::Image;
use madcawl_paint::{Item, PageImages, Raster, RectF, paint, paint_with_images};
use madcawl_str::atom;

fn imgs(dom: &Dom) -> Vec<madcawl_dom::NodeId> {
    dom.descendants(dom.document())
        .filter(|&n| dom.kind(n) == NodeKind::Element && dom.local_name(n) == Some(atom!("img")))
        .collect()
}

// 2x1: opaque red, then blue at half alpha, premultiplied BGRA
fn two() -> Arc<Image> {
    Arc::new(Image {
        width: 2,
        height: 1,
        data: vec![0, 0, 255, 255, 128, 0, 0, 128],
    })
}

const PAGE: &str = "<body style='margin:0'>\
    <img style='display:block;padding:3px;border:1px solid #000;width:4px;height:2px'>\
    <img style='display:block;opacity:0.5'>\
    <img style='display:block;width:10px;height:10px'>";

#[test]
fn pictures_refer_to_one_table_entry_and_failed_images_keep_the_frame() {
    let dom = parse(PAGE);
    let st = style(&dom);
    let mut plain = layout(&dom, &st);
    let before = paint(&mut plain, &dom, &st, None);
    let mut empty = layout(&dom, &st).with_images(Default::default());
    let same = paint_with_images(&mut empty, &dom, &st, None, &PageImages::default());
    assert_eq!(before.entries, same.entries);
    assert!(same.images.is_empty());

    let n = imgs(&dom);
    let mut images = PageImages::default();
    let img = two();
    images.insert(n[0], img.clone());
    images.insert(n[1], img);
    let mut l = layout(&dom, &st).with_images(images.sizes());
    let list = paint_with_images(&mut l, &dom, &st, None, &images);
    assert_eq!(list.images.len(), 1);
    let pics: Vec<_> = list
        .entries
        .iter()
        .filter_map(|e| match e.item {
            Item::Picture { rect, image, alpha } => Some((rect, image, alpha)),
            _ => None,
        })
        .collect();
    let r = |x, y, w, h| RectF { x, y, w, h };
    assert_eq!(
        pics,
        [
            (r(4.0, 4.0, 4.0, 2.0), 0, 255),
            (r(0.0, 10.0, 2.0, 1.0), 0, 128)
        ]
    );
    let frames: Vec<_> = list
        .entries
        .iter()
        .filter_map(|e| match e.item {
            Item::Image { rect } => Some(rect),
            _ => None,
        })
        .collect();
    assert_eq!(frames, [r(0.0, 11.0, 10.0, 10.0)]);
}

#[test]
fn the_raster_draws_the_pixels_scaled() {
    let dom = parse(
        "<body style='margin:0;background:#fff'><img style='display:block;width:4px;height:2px'>",
    );
    let st = style(&dom);
    let mut images = PageImages::default();
    images.insert(imgs(&dom)[0], two());
    let mut l = layout(&dom, &st).with_images(images.sizes());
    let list = paint_with_images(&mut l, &dom, &st, Some(VIEW), &images);
    for scale in [1.0f32, 2.0] {
        let bm = Raster { view: VIEW, scale }.draw(&list, &mut l.shaper().fonts);
        let s = scale as usize;
        for y in 0..2 * s {
            for x in 0..4 * s {
                let want = if x < 2 * s {
                    [0, 0, 255, 255]
                } else {
                    [255, 127, 127, 255]
                };
                assert_eq!(bm.pixel(x, y), want, "({x}, {y}) at {scale}");
            }
        }
        assert_eq!(bm.pixel(4 * s, 0), [255, 255, 255, 255]);
        assert_eq!(bm.pixel(0, 2 * s), [255, 255, 255, 255]);
    }
}
