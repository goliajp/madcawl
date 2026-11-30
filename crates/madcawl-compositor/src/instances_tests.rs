use super::*;
use madcawl_wire::dlist::{Border, Glyph, line};
use madcawl_wire::dlist_write::Writer;

const ATLAS: AtlasShape = AtlasShape { pages: 2, side: 256 };
const VIEW: View = View { scroll_x: 0, scroll_y: 100, width: 300, height: 200 };

fn header() -> Header {
    Header { version: 1, entries: 0, body: 0, scale: 100, width: 300, height: 2000, generation: 1, canvas: [255; 4], glyphs: 0, atlas: 0 }
}

fn list(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut b = vec![0u8; 1 << 16];
    let mut w = Writer::new(&mut b);
    f(&mut w);
    w.finish(header());
    b
}

fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

#[test]
fn rects_move_by_the_scroll_and_those_outside_the_view_go() {
    let l = list(|w| {
        w.rect(0, r(10.5, 150.0, 20.0, 10.25), [255, 0, 0, 255]);
        w.rect(0, r(10.0, 10.0, 20.0, 20.0), [0, 255, 0, 255]);
        w.rect(0, r(10.0, 150.0, 20.0, 20.0), [0, 0, 255, 0]);
    });
    let mut b = Builder::default();
    let built = b.build(&l, ATLAS, VIEW).unwrap().1;
    assert_eq!((built.instances, built.cut), (1, false), "one above the view, one clear");
    let i = b.instances[0];
    assert_eq!(i.a, [10.5, 50.0, 30.5, 60.25]);
    assert_eq!(i.bbox, [10.0, 50.0, 31.0, 61.0]);
    assert_eq!(i.color, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_clip_cuts_the_box_and_rides_with_the_instance() {
    let l = list(|w| {
        let c = w.clip(0, r(0.0, 120.0, 15.0, 20.0));
        w.rect(c, r(10.0, 110.0, 100.0, 100.0), [0, 0, 0, 128]);
        w.rect(c, r(50.0, 110.0, 10.0, 10.0), [0, 0, 0, 255]);
    });
    let mut b = Builder::default();
    assert_eq!(b.build(&l, ATLAS, VIEW).unwrap().1.instances, 1, "the second lies outside its clip");
    let i = b.instances[0];
    assert_eq!(i.clip, [0.0, 20.0, 15.0, 40.0]);
    assert_eq!(i.bbox, [10.0, 20.0, 15.0, 40.0]);
    assert!((i.color[3] - 128.0 / 255.0).abs() < 1e-6);
}

#[test]
fn glyphs_land_on_whole_pixels_and_batch_by_page() {
    let g = |x, page| Glyph { x, y: 130, page, ax: 3, ay: 4, w: 7, h: 9 };
    let l = list(|w| {
        w.rect(0, r(0.0, 100.0, 5.0, 5.0), [9, 9, 9, 255]);
        w.run(0, [0, 0, 0, 255]);
        w.glyph(g(-3, 0));
        w.glyph(g(10, 0));
        w.glyph(g(20, 1));
        w.rect(0, r(0.0, 100.0, 5.0, 5.0), [9, 9, 9, 255]);
        w.run(0, [0, 0, 0, 255]);
        w.glyph(g(30, 0));
    });
    let mut b = Builder::default();
    assert_eq!(b.build(&l, ATLAS, VIEW).unwrap().1.instances, 6);
    assert_eq!(b.instances[1].a, [-3.0, 30.0, 4.0, 39.0]);
    assert_eq!(b.instances[1].bbox, [0.0, 30.0, 4.0, 39.0], "cut at the view's left edge");
    assert_eq!(b.instances[1].b[..2], [3.0, 4.0]);
    let pages: Vec<_> = b.batches.iter().map(|x| (x.page, x.start, x.count)).collect();
    assert_eq!(pages, [(Some(0), 0, 3), (Some(1), 3, 2), (Some(0), 5, 1)]);
}

#[test]
fn past_the_cap_instances_are_left_out_and_the_frame_says_so() {
    let l = list(|w| (0..10).for_each(|i| w.rect(0, r(i as f32, 120.0, 1.0, 1.0), [0, 0, 0, 255])));
    let mut b = Builder::new(4);
    let built = b.build(&l, ATLAS, VIEW).unwrap().1;
    assert_eq!((built.instances, built.cut), (4, true));
}

#[test]
fn a_bad_list_builds_nothing() {
    let mut l = list(|w| w.rect(0, r(0.0, 120.0, 1.0, 1.0), [0, 0, 0, 255]));
    l[64 + 8 + 8..64 + 8 + 12].copy_from_slice(&f32::NAN.to_le_bytes());
    let mut b = Builder::default();
    assert!(b.build(&l, ATLAS, VIEW).is_err());
}

fn border(lines: [u8; 4], width: f32) -> Vec<u8> {
    list(|w| {
        let b = Border { rect: r(10.0, 110.0, 120.0, 60.0), widths: [width; 4], colors: [[200, 100, 50, 255]; 4], lines };
        w.border(0, &b);
    })
}

#[test]
fn borders_make_the_shapes_the_cpu_raster_draws() {
    let mut b = Builder::default();
    let count = |b: &mut Builder, l: Vec<u8>| b.build(&l, ATLAS, VIEW).unwrap().1.instances;
    assert_eq!(count(&mut b, border([line::SOLID; 4], 4.0)), 4);
    assert!(b.instances.iter().all(|i| i.kind[0] == shape::QUAD));
    assert_eq!(count(&mut b, border([line::DOUBLE; 4], 6.0)), 8);
    assert_eq!(count(&mut b, border([line::DOUBLE; 4], 2.0)), 4, "too thin for two lines");
    assert_eq!(count(&mut b, border([line::GROOVE; 4], 4.0)), 8);
    // top: from x 12 to 128, length 116, a dash every 24 px: 5
    let top = |b: &mut Builder| b.instances.iter().filter(|i| i.a[1] == i.a[3] && i.a[1] < 15.0).count();
    count(&mut b, border([line::DASHED, line::SOLID, line::SOLID, line::SOLID], 4.0));
    assert_eq!(top(&mut b), 5);
    // dots every 8 px from 12 to 128: 15
    count(&mut b, border([line::DOTTED, line::SOLID, line::SOLID, line::SOLID], 4.0));
    assert_eq!(b.instances.iter().filter(|i| i.kind[0] == shape::DOT).count(), 15);
    // the inset top side is in shadow: 0.6 of each channel
    count(&mut b, border([line::INSET; 4], 4.0));
    assert!((b.instances[0].color[0] - 120.0 / 255.0).abs() < 1e-6);
}

#[test]
fn hairline_dashes_stop_at_the_cap() {
    let mut b = Builder::default();
    let l = list(|w| {
        let b = Border { rect: r(0.0, 0.0, 300.0, 2000.0), widths: [1e-6; 4], colors: [[0, 0, 0, 255]; 4], lines: [line::DOTTED; 4] };
        w.border(0, &b);
    });
    let built = b.build(&l, ATLAS, View { scroll_y: 0, ..VIEW }).unwrap().1;
    assert!(built.cut);
    // so thin the count of dashes is past any integer
    let l = list(|w| {
        let b = Border { rect: r(0.0, 0.0, 300.0, 2000.0), widths: [f32::MIN_POSITIVE; 4], colors: [[0, 0, 0, 255]; 4], lines: [line::DASHED; 4] };
        w.border(0, &b);
    });
    assert!(b.build(&l, ATLAS, View { scroll_y: 0, ..VIEW }).unwrap().1.cut);
}

#[test]
fn quads_are_turned_clockwise() {
    let mut b = Builder::default();
    b.build(&border([line::SOLID; 4], 4.0), ATLAS, VIEW).unwrap();
    for i in &b.instances {
        let p = [(i.a[0], i.a[1]), (i.a[2], i.a[3]), (i.b[0], i.b[1]), (i.b[2], i.b[3])];
        let area: f32 = (0..4).map(|k| p[k].0 * p[(k + 1) % 4].1 - p[(k + 1) % 4].0 * p[k].1).sum();
        assert!(area >= 0.0, "{p:?}");
    }
}

#[test]
fn borders_outside_the_view_or_their_clip_cost_one_step_each() {
    let dashed = |w: &mut Writer, clip: u16, y: f32| {
        let b = Border { rect: r(0.0, y, 300.0, 40.0), widths: [1e-3; 4], colors: [[0, 0, 0, 255]; 4], lines: [line::DASHED; 4] };
        w.border(clip, &b);
    };
    let mut l = vec![0u8; 1 << 18];
    let mut w = Writer::new(&mut l);
    (0..2000).for_each(|i| dashed(&mut w, 0, 400.0 + (i % 1500) as f32));
    let c = w.clip(0, r(0.0, 0.0, 300.0, 50.0));
    (0..2000).for_each(|_| dashed(&mut w, c, 150.0));
    w.finish(header());
    let mut b = Builder::default();
    let (head, built) = b.build(&l, ATLAS, VIEW).unwrap();
    assert_eq!(head.entries, 4001);
    assert_eq!((built.instances, built.cut, built.steps), (0, false, 4001), "below the view, or in view but outside the clip");
}

#[test]
fn of_a_long_dashed_side_only_the_dashes_in_view_are_made() {
    let l = list(|w| {
        let b = Border { rect: r(10.0, 0.0, 4.0, 2000.0), widths: [0.0, 0.0, 0.0, 2.0], colors: [[0, 0, 0, 255]; 4], lines: [line::DASHED; 4] };
        w.border(0, &b);
    });
    let mut b = Builder::default();
    let built = b.build(&l, ATLAS, VIEW).unwrap().1;
    // a dash every 12 px down the side; the view shows 200 of its 2000 px
    assert!((16..=19).contains(&built.instances), "{built:?}");
    // a segment just past an edge may be looked at and cover no pixel of the view
    assert!(built.steps <= 1 + built.instances as u64 + 2, "only the segments in view are looked at: {built:?}");
}

#[test]
fn hairline_borders_through_the_view_stop_at_the_frames_dash_cap() {
    let l = list(|w| {
        for _ in 0..64 {
            let b = Border { rect: r(0.0, 100.0, 300.0, 200.0), widths: [1e-3; 4], colors: [[0, 0, 0, 255]; 4], lines: [line::DOTTED; 4] };
            w.border(0, &b);
        }
    });
    let mut b = Builder::default();
    let built = b.build(&l, ATLAS, VIEW).unwrap().1;
    assert!(built.cut);
    assert!(built.steps <= 64 + MAX_DASHES, "{built:?}");
}

#[test]
fn past_the_cover_cap_the_frame_is_cut() {
    let l = list(|w| (0..20).for_each(|_| w.rect(0, r(0.0, 100.0, 300.0, 200.0), [0, 0, 0, 255])));
    let mut b = Builder::default();
    b.set_max_cover(8.0);
    let built = b.build(&l, ATLAS, VIEW).unwrap().1;
    assert_eq!((built.instances, built.cut, built.cover), (8, true, 8.0));
    let half = list(|w| (0..20).for_each(|_| w.rect(0, r(0.0, 100.0, 150.0, 200.0), [0, 0, 0, 255])));
    assert_eq!(b.build(&half, ATLAS, VIEW).unwrap().1.instances, 16);
}

#[test]
fn a_list_that_skipped_the_check_draws_less_and_never_panics() {
    let mut l = list(|w| {
        let c = w.clip(0, r(0.0, 100.0, 50.0, 50.0));
        w.rect(c, r(0.0, 100.0, 10.0, 10.0), [0, 0, 0, 255]);
        w.run(0, [0, 0, 0, 255]);
        w.glyph(Glyph { x: 1, y: 120, page: 9, ax: 0, ay: 0, w: 4, h: 4 });
    });
    let head = madcawl_wire::dlist_check::check(&l, ATLAS);
    assert!(head.is_err(), "page 9 is not in the atlas");
    let h = Header { body: 200, glyphs: 1, entries: 4, ..header() };
    // the rect names clip 5, which does not exist; the run states a million glyphs
    l[64 + 24 + 2] = 5;
    let run = 64 + 24 + 28;
    l[run + 12..run + 16].copy_from_slice(&1_000_000u32.to_le_bytes());
    let mut b = Builder::default();
    let built = b.instances_of(&l, &h, VIEW);
    assert_eq!(built.instances, 1, "only the glyph, its page left for the GPU side to find missing");
    assert!(b.instances_of(&l[..70], &h, VIEW).instances == 0);
    assert!(b.instances_of(&[], &h, VIEW).instances == 0);
}
