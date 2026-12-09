use madcawl_text::Fonts;

use super::paint::blend;
use crate::list::{DisplayList, Item, Line, RectF, Rgba};
use crate::raster::{Bitmap, Raster};

const VIEW: RectF = RectF {
    x: 0.0,
    y: 0.0,
    w: 40.0,
    h: 20.0,
};

fn draw(list: &DisplayList, fonts: &mut Fonts, scale: f32) -> Bitmap {
    Raster { view: VIEW, scale }.draw(list, fonts)
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> RectF {
    RectF { x, y, w, h }
}

#[test]
fn blending_is_premultiplied_over_srgb_values() {
    let mut px = [255, 255, 255, 255];
    blend(&mut px, Rgba([255, 0, 0, 255]), 255);
    assert_eq!(px, [0, 0, 255, 255]);
    let mut px = [255, 255, 255, 255];
    blend(&mut px, Rgba::BLACK, 128);
    assert_eq!(px, [127, 127, 127, 255]);
    // half-transparent red at half coverage over transparent
    let mut px = [0, 0, 0, 0];
    blend(&mut px, Rgba([255, 0, 0, 128]), 128);
    assert_eq!(px, [0, 0, 64, 64]);
    let mut px = [9, 9, 9, 9];
    blend(&mut px, Rgba::BLACK, 0);
    assert_eq!(px, [9, 9, 9, 9]);
    // translucent colors, as CoreGraphics fills them (8-bit premultiplied BGRA, read back)
    for (dst, c, cov, cg) in [
        ([255; 4], [77, 179, 26, 77], 31, [247, 253, 249, 255]),
        ([255; 4], [255, 0, 0, 128], 255, [127, 127, 255, 255]),
        ([0; 4], [10, 200, 90, 100], 127, [17, 39, 2, 50]),
        (
            [77, 51, 26, 128],
            [230, 51, 128, 204],
            191,
            [107, 51, 148, 204],
        ),
    ] {
        let mut px = dst;
        blend(&mut px, Rgba(c), cov);
        assert_eq!(px, cg, "{c:?} at {cov} over {dst:?}");
    }
}

#[test]
fn rectangles_cover_the_pixels_their_edges_cross_by_area() {
    let mut list = DisplayList::default();
    let r = rect(1.5, 2.0, 2.0, 1.0);
    list.push(
        Item::Rect {
            rect: r,
            color: Rgba::BLACK,
        },
        r,
        0,
    );
    let bm = draw(&list, &mut Fonts::new(), 1.0);
    // half covered: a coverage of 127, truncated as CoreGraphics takes it, leaves 128 of the white
    assert_eq!(bm.pixel(1, 2), [128, 128, 128, 255]);
    assert_eq!(bm.pixel(2, 2), [0, 0, 0, 255]);
    assert_eq!(bm.pixel(3, 2), [128, 128, 128, 255]);
    assert_eq!(bm.pixel(2, 3), [255, 255, 255, 255]);
    // at scale 2 the same rectangle lies on whole device pixels
    let bm = draw(&list, &mut Fonts::new(), 2.0);
    assert_eq!((bm.pixel(2, 4), bm.pixel(3, 5)), ([255; 4], [0, 0, 0, 255]));
}

#[test]
fn entries_stay_inside_their_clip() {
    let mut list = DisplayList::default();
    let clip = list.clip(0, rect(0.0, 0.0, 5.0, 5.0));
    let r = rect(0.0, 0.0, 20.0, 20.0);
    list.push(
        Item::Rect {
            rect: r,
            color: Rgba::BLACK,
        },
        r,
        clip,
    );
    list.push(
        Item::Border {
            rect: r,
            widths: [2.0; 4],
            colors: [Rgba([255, 0, 0, 255]); 4],
            lines: [Line::Solid; 4],
        },
        r,
        clip,
    );
    let bm = draw(&list, &mut Fonts::new(), 1.0);
    assert_eq!(bm.pixel(4, 4), [0, 0, 0, 255]);
    assert_eq!(bm.pixel(0, 4), [0, 0, 255, 255]);
    assert_eq!(bm.pixel(5, 4), [255; 4]);
    assert_eq!(bm.pixel(18, 1), [255; 4]);
}

#[test]
fn dashed_and_dotted_borders_leave_gaps() {
    let mut list = DisplayList::default();
    for (line, y) in [(Line::Dashed, 0.0), (Line::Dotted, 10.0)] {
        let r = rect(0.0, y, 40.0, 4.0);
        list.push(
            Item::Border {
                rect: r,
                widths: [2.0, 0.0, 0.0, 0.0],
                colors: [Rgba::BLACK; 4],
                lines: [line; 4],
            },
            r,
            0,
        );
    }
    let bm = draw(&list, &mut Fonts::new(), 1.0);
    let row = |y: usize| -> Vec<bool> { (0..40).map(|x| bm.pixel(x, y)[0] < 128).collect() };
    // dashes 6 px long, gaps as long, from the side's start
    let dashed = row(1);
    assert!(dashed[1] && dashed[4] && !dashed[8] && !dashed[10] && dashed[13]);
    // dots 2 px across every 4 px, centered on the side's start and on
    let dotted = row(11);
    let inked = dotted.iter().filter(|&&b| b).count();
    assert!((12..=24).contains(&inked), "{dotted:?}");
    assert!(!dotted[2] && !dotted[6], "{dotted:?}");
}

#[test]
fn images_draw_a_gray_outline() {
    let mut list = DisplayList::default();
    let r = rect(10.0, 2.0, 10.0, 10.0);
    list.push(Item::Image { rect: r }, r, 0);
    let bm = draw(&list, &mut Fonts::new(), 1.0);
    assert_eq!(bm.pixel(10, 5), [199, 199, 199, 255]);
    assert_eq!(bm.pixel(19, 11), [199, 199, 199, 255]);
    assert_eq!(bm.pixel(15, 6), [255; 4]);
    // off the pixel grid, a pixel where the top and left sides meet is covered by the area it has of the
    // frame, three quarters, not by the two sides blended one over the other
    let mut list = DisplayList::default();
    let r = rect(10.5, 2.5, 10.0, 10.0);
    list.push(Item::Image { rect: r }, r, 0);
    let bm = draw(&list, &mut Fonts::new(), 1.0);
    let v = bm.pixel(11, 3)[0];
    assert!(v.abs_diff(213) <= 1, "{v}");
    // a box 1px wide is all frame
    let mut list = DisplayList::default();
    let r = rect(10.0, 2.0, 1.0, 10.0);
    list.push(Item::Image { rect: r }, r, 0);
    let bm = draw(&list, &mut Fonts::new(), 2.0);
    assert_eq!(bm.pixel(21, 10), [199, 199, 199, 255]);
}

#[cfg(target_os = "macos")]
#[test]
fn glyphs_draw_upright_on_their_baseline_the_same_every_time() {
    let mut fonts = Fonts::new();
    let path = std::path::Path::new("/System/Library/Fonts/Helvetica.ttc");
    assert!(fonts.add_file(path).expect("Helvetica") > 0);
    let face = fonts.named("Helvetica").expect("Helvetica");
    let mut list = DisplayList::default();
    let (mut ids, mut advances) = (Vec::new(), Vec::new());
    fonts.nominal_glyphs(face, 16.0, &[b'H' as u16], &mut ids, &mut advances);
    let glyph = ids[0];
    assert_ne!(glyph, 0);
    list.glyphs = (0..3)
        .map(|k| crate::list::GlyphPos {
            id: glyph,
            x: 2.0 + 10.3 * k as f32,
            y: 16.0,
        })
        .collect();
    let r = rect(0.0, 0.0, 40.0, 20.0);
    list.push(
        Item::Glyphs {
            face,
            size: 16.0,
            color: Rgba::BLACK,
            glyphs: 0..3,
        },
        r,
        0,
    );
    let a = draw(&list, &mut fonts, 1.0);
    let b = draw(&list, &mut fonts, 1.0);
    assert_eq!(a.data, b.data);
    let ink: Vec<usize> = (0..20)
        .filter(|&y| (0..40).any(|x| a.pixel(x, y)[0] < 128))
        .collect();
    // an H of 16 px is about 11.5 px tall, standing on row 16
    assert_eq!(ink.last(), Some(&15), "{ink:?}");
    assert!(ink.len() >= 11 && ink.len() <= 13, "{ink:?}");
    // the first H above its crossbar: its left stem dark, its counter light
    assert!(
        a.pixel(3, 6)[0].min(a.pixel(4, 6)[0]) < 100,
        "{:?}",
        a.pixel(3, 6)
    );
    assert!(a.pixel(7, 6)[0] > 200, "{:?}", a.pixel(7, 6));
}

#[test]
fn borders_wider_than_one_coverage_mask_are_drawn_whole() {
    let view = rect(0.0, 0.0, 1500.0, 1200.0);
    let r = rect(0.0, 0.0, 1500.0, 1200.0);
    let mut list = DisplayList::default();
    list.push(
        Item::Border {
            rect: r,
            widths: [4.0; 4],
            colors: [Rgba::BLACK; 4],
            lines: [Line::Solid; 4],
        },
        r,
        0,
    );
    // 3000 by 2400 device pixels: every side is longer than a coverage mask
    let bm = Raster { view, scale: 2.0 }.draw(&list, &mut Fonts::new());
    for (x, y) in [(2500, 3), (1024, 3), (3, 2300), (2996, 1500), (1500, 2396)] {
        assert_eq!(bm.pixel(x, y), [0, 0, 0, 255], "({x}, {y})");
    }
    assert_eq!(bm.pixel(1500, 1200), [255; 4]);
}

#[test]
fn a_dashed_side_draws_only_the_dashes_in_its_clip() {
    let mut list = DisplayList::default();
    let r = rect(0.0, 0.0, 40.0, 20.0);
    // a 1e-4 px wide dashed border on a side 4e8 px long would be 7e11 dashes
    let long = rect(0.0, 0.0, 4.0e8, 20.0);
    list.push(
        Item::Border {
            rect: long,
            widths: [1.0e-4, 0.0, 0.0, 0.0],
            colors: [Rgba::BLACK; 4],
            lines: [Line::Dashed; 4],
        },
        r,
        0,
    );
    let bm = draw(&list, &mut Fonts::new(), 1.0);
    assert_eq!(bm.pixel(5, 10), [255; 4]);
}
