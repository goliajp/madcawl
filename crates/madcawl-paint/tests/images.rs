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

// one opaque color, `w` by `h` pixels, premultiplied BGRA
fn solid(w: u32, h: u32, bgra: [u8; 4]) -> Arc<Image> {
    Arc::new(Image {
        width: w,
        height: h,
        data: bgra.repeat((w * h) as usize),
    })
}

#[test]
fn what_is_listed_after_a_picture_is_drawn_over_it() {
    // a positioned box and text, both listed after the image and both over it; the CoreGraphics raster
    // writes the image's pixels itself between its own drawing calls
    let dom = parse(
        "<body style='margin:0;background:#fff'><img style='display:block;width:60px;height:30px'>\
         <div style='position:absolute;left:0;top:0;width:10px;height:10px;background:#0f0'></div>\
         <div style='position:absolute;left:20px;top:0;font:24px sans-serif;color:#000'>W</div>",
    );
    let st = style(&dom);
    let mut images = PageImages::default();
    images.insert(imgs(&dom)[0], solid(3, 2, [0, 0, 255, 255]));
    let mut l = layout(&dom, &st).with_images(images.sizes());
    let list = paint_with_images(&mut l, &dom, &st, Some(VIEW), &images);
    let at = |f: fn(&Item) -> bool| list.entries.iter().position(|e| f(&e.item)).unwrap();
    let pic = at(|i| matches!(i, Item::Picture { .. }));
    assert!(pic < at(|i| matches!(i, Item::Rect { color, .. } if color.0 == [0, 255, 0, 255])));
    assert!(pic < at(|i| matches!(i, Item::Glyphs { .. })));
    let bm = Raster {
        view: VIEW,
        scale: 2.0,
    }
    .draw(&list, &mut l.shaper().fonts);
    // BGRA: the box is green, the image red where neither covers it
    assert_eq!(bm.pixel(10, 10), [0, 255, 0, 255]);
    assert_eq!(bm.pixel(110, 50), [0, 0, 255, 255]);
    let dark = (40..100)
        .flat_map(|x| (0..60).map(move |y| (x, y)))
        .filter(|&(x, y)| bm.pixel(x, y)[2] < 64)
        .count();
    assert!(
        dark > 20,
        "the glyph is drawn over the image ({dark} dark pixels)"
    );
}

// FNV-1a of a bitmap's size and pixels
fn hash(bm: &madcawl_paint::Bitmap) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let size = [bm.width as u64, bm.height as u64];
    for b in size
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .chain(bm.data.iter().copied())
    {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[test]
fn both_rasters_give_the_same_image_pixels() {
    // no text and only whole-pixel edges, so the bitmap is the same for the raster drawn here and the
    // CoreGraphics one; the hash is pinned so that each build is checked against the other
    let dom = parse(
        "<body style='margin:0;background:#3c6'>\
         <img style='display:block;width:7px;height:5px;margin-left:3px'>\
         <img style='display:block;width:31px;height:2px;opacity:0.6'>\
         <div style='overflow:hidden;width:9px;height:4px'><img style='display:block;width:20px;height:9px'></div>",
    );
    let st = style(&dom);
    let n = imgs(&dom);
    // 3x2 with alpha, premultiplied, and an 11x7 ramp
    let a = Arc::new(Image {
        width: 3,
        height: 2,
        data: vec![
            10, 20, 30, 255, 0, 0, 0, 0, 40, 30, 20, 100, 90, 80, 70, 200, 1, 2, 3, 4, 50, 0, 50,
            50,
        ],
    });
    let ramp = Arc::new(Image {
        width: 11,
        height: 7,
        data: (0..77u32)
            .flat_map(|i| [(i * 3) as u8, (i * 7 % 256) as u8, (255 - i * 2) as u8, 255])
            .collect(),
    });
    let mut images = PageImages::default();
    images.insert(n[0], a.clone());
    images.insert(n[1], ramp.clone());
    images.insert(n[2], ramp);
    let mut l = layout(&dom, &st).with_images(images.sizes());
    let list = paint_with_images(&mut l, &dom, &st, Some(VIEW), &images);
    let got: Vec<u64> = [1.0f32, 2.0, 3.0]
        .iter()
        .map(|&scale| hash(&Raster { view: VIEW, scale }.draw(&list, &mut l.shaper().fonts)))
        .collect();
    assert_eq!(got, PINNED, "{got:#x?}");
}

const PINNED: [u64; 3] = [
    0xe48c_1525_83fb_7e57,
    0x9dbe_e387_259f_08ea,
    0xf818_8bb8_7659_47e0,
];
