//! The rules of each layer on small made-up pages.

use super::*;
use crate::model::{HEIGHT_BY_CONTENT, IRect, Kind, NONE, Page, Para, Rec, WIDTH_BY_CONTENT};

const W: usize = 100;
const H: usize = 100;

fn rec(kind: Kind, depth: u16, node: u32, para: u32, segs: (u32, u32), rect: [f32; 4]) -> Rec {
    Rec {
        kind,
        depth,
        node,
        para,
        segs,
        rect,
        fit: 0,
    }
}

fn ir(x0: i32, y0: i32, x1: i32, y1: i32) -> IRect {
    IRect { x0, y0, x1, y1 }
}

// a body box holding a paragraph of two lines (paragraph 5) and a box after it, the body and the
// paragraph's box of `auto` height
fn page() -> Page {
    let mut p = Page {
        error: None,
        scale: 1.0,
        height: 100.0,
        recs: vec![
            rec(Kind::Box, 0, 1, NONE, (0, 0), [0.0, 0.0, 100.0, 100.0]),
            rec(Kind::Box, 1, 2, NONE, (0, 0), [0.0, 0.0, 100.0, 40.0]),
            rec(Kind::Line, 2, NONE, 5, (0, 0), [0.0, 0.0, 100.0, 20.0]),
            rec(Kind::Text, 3, 3, 5, (0, 3), [0.0, 0.0, 80.0, 20.0]),
            rec(Kind::Line, 2, NONE, 5, (0, 0), [0.0, 20.0, 100.0, 20.0]),
            rec(Kind::Text, 3, 3, 5, (3, 2), [0.0, 20.0, 50.0, 20.0]),
            rec(Kind::Box, 1, 4, NONE, (0, 0), [0.0, 60.0, 50.0, 30.0]),
        ],
        paras: vec![Para {
            id: 5,
            faces: "Times-Roman".into(),
            glyphs: 42,
        }],
        ink: vec![],
        nontext: vec![ir(-1, 59, 51, 91)],
        width_px: W,
        height_px: H,
        bitmap: vec![255; W * H * 4],
        text: vec![0; W * H],
    };
    p.recs[0].fit = HEIGHT_BY_CONTENT;
    p.recs[1].fit = HEIGHT_BY_CONTENT;
    p
}

fn lines() -> Lines {
    Lines::default()
}

#[test]
fn the_same_page_passes_every_layer() {
    let v = judge(&page(), &page(), &lines());
    assert_eq!(
        [v.a.status, v.b.status, v.c.status],
        [Status::Pass; 3],
        "{v:?}"
    );
    assert_eq!(v.cut, None);
}

#[test]
fn a_box_may_move_a_css_px_on_each_edge() {
    let mut r = page();
    r.recs[6].rect[2] += 1.0;
    assert_eq!(judge(&page(), &r, &lines()).a.status, Status::Pass);
    r.recs[6].rect[1] += 1.5;
    let v = judge(&page(), &r, &lines());
    assert_eq!(v.a.status, Status::Fail);
    assert!(v.a.why.contains("top edge"), "{}", v.a.why);
    let mut r = page();
    r.height += 2.0;
    assert!(judge(&page(), &r, &lines()).a.why.contains("page height"));
}

#[test]
fn an_excluded_paragraph_stops_the_comparison_and_excludes_the_page() {
    let mut r = page();
    r.paras[0].faces = "LastResort".into();
    // the paragraph is taller, which moves the box after it and the bottom of the box it is in
    r.recs[1].rect[3] = 45.0;
    r.recs[6].rect[1] = 65.0;
    r.height = 110.0;
    let v = judge(&page(), &r, &lines());
    let cut = v.cut.as_ref().expect("cut");
    assert_eq!(cut.index, 2, "at the paragraph's first line");
    assert_eq!(cut.y, 0.0);
    assert!(cut.excluded.as_deref().unwrap().contains("LastResort"));
    assert_eq!(v.a.status, Status::Excluded, "{}", v.a.why);
    assert!(v.held_bottom && !v.held_right);
    // the bottom of a box holding it whose height is given is compared
    let (mut o2, mut r2) = (page(), r.clone());
    o2.recs[1].fit = 0;
    r2.recs[1].fit = 0;
    let v = judge(&o2, &r2, &lines());
    assert_eq!(v.a.status, Status::Fail);
    assert!(v.a.why.contains("bottom edge"), "{}", v.a.why);
    // the box holding it is still compared by its position
    r.recs[1].rect[0] = 3.0;
    let v = judge(&page(), &r, &lines());
    assert_eq!(v.a.status, Status::Fail);
    assert!(v.a.why.contains("left edge"));
    let mut r = page();
    r.paras[0].glyphs = 43;
    let v = judge(&page(), &r, &lines());
    assert!(v.cut.unwrap().excluded.unwrap().contains("glyph ids"));
    // glyphs on one side only excludes; on neither side does not
    let mut r = page();
    r.paras.clear();
    let v = judge(&page(), &r, &lines());
    assert!(v.cut.unwrap().excluded.unwrap().contains("only one side"));
    let mut o = page();
    o.paras.clear();
    let v = judge(&o, &r, &lines());
    assert_eq!((v.cut, v.a.status), (None, Status::Pass));
}

#[test]
fn different_line_breaks_stop_the_comparison_without_excluding() {
    let mut r = page();
    r.recs[3].segs = (0, 2);
    r.recs[5].segs = (2, 3);
    r.recs[6].rect[1] = 70.0;
    let v = judge(&page(), &r, &lines());
    let cut = v.cut.expect("cut");
    assert!(cut.breaks && cut.excluded.is_none());
    assert_eq!(v.a.status, Status::Pass);
    // fragment lists out of step elsewhere fail
    let mut r = page();
    r.recs[6].node = 9;
    let v = judge(&page(), &r, &lines());
    assert_eq!(v.a.status, Status::Fail);
    assert!(v.a.why.contains("fragment 6"), "{}", v.a.why);
}

#[test]
fn a_cut_paragraph_stops_rows_from_the_top_of_the_box_its_lines_are_in() {
    let mut o = page();
    o.recs[1].rect[1] = 4.0;
    for x in &mut o.recs[2..6] {
        x.rect[1] += 10.0;
    }
    let mut r = o.clone();
    r.recs[3].segs = (0, 2);
    r.recs[5].segs = (2, 3);
    let cut = judge(&o, &r, &lines()).cut.expect("cut");
    assert_eq!((cut.index, cut.y), (2, 4.0));
}

fn paint(p: &mut Page, r: IRect, v: u8) {
    for y in r.y0..r.y1 {
        for x in r.x0..r.x1 {
            let i = (y as usize * W + x as usize) * 4;
            p.bitmap[i..i + 3].fill(v);
        }
    }
}

#[test]
fn b_allows_a_share_of_pixels_to_differ_outside_glyphs() {
    // the compared area: 51 x 32 = 1632 pixels; 0.5% of it is 8.16
    let mut r = page();
    paint(&mut r, ir(0, 60, 8, 61), 0);
    assert_eq!(judge(&page(), &r, &lines()).b.status, Status::Pass);
    paint(&mut r, ir(0, 61, 1, 62), 0);
    let v = judge(&page(), &r, &lines());
    assert_eq!(v.b.status, Status::Fail);
    assert!(v.b.why.starts_with("9 of 1632"), "{}", v.b.why);
    // a difference of two in a channel is the same
    let mut r = page();
    paint(&mut r, ir(0, 60, 50, 90), 253);
    assert_eq!(judge(&page(), &r, &lines()).b.status, Status::Pass);
    // pixels near a glyph are not compared
    let mut o = page();
    o.ink = vec![ir(0, 60, 10, 70)];
    let mut r = o.clone();
    paint(&mut r, ir(0, 60, 11, 71), 0);
    assert_eq!(judge(&o, &r, &lines()).b.status, Status::Pass);
    let mut r = page();
    r.text[80 * W + 40] = 9;
    paint(&mut r, ir(39, 79, 42, 82), 0);
    assert_eq!(judge(&page(), &r, &lines()).b.status, Status::Pass);
}

fn cover(p: &mut Page, r: IRect, v: u8) {
    for y in r.y0..r.y1 {
        for x in r.x0..r.x1 {
            p.text[y as usize * W + x as usize] = v;
        }
    }
}

#[test]
fn c_compares_coverage_sums_by_share_or_floor() {
    let mut o = page();
    // a 10 x 10 glyph at full coverage: 25500
    o.ink = vec![ir(10, 10, 20, 20)];
    cover(&mut o, ir(10, 10, 20, 20), 255);
    let mut r = o.clone();
    // 8% of 25500 is 2040: eight pixels lighter by 255 stay inside
    cover(&mut r, ir(10, 10, 18, 11), 0);
    let v = judge(&o, &r, &lines());
    assert_eq!(v.c.status, Status::Pass, "{}", v.c.why);
    assert_eq!(v.ratios.len(), 1);
    assert!((v.ratios[0].0 - 2040.0 / 25500.0).abs() < 1e-9);
    cover(&mut r, ir(18, 10, 19, 11), 0);
    assert_eq!(judge(&o, &r, &lines()).c.status, Status::Fail);
    // a faint glyph is held to the floor of 64
    let mut o = page();
    o.ink = vec![ir(10, 10, 12, 12)];
    cover(&mut o, ir(10, 10, 12, 12), 10);
    let mut r = o.clone();
    cover(&mut r, ir(10, 10, 12, 12), 26);
    assert_eq!(judge(&o, &r, &lines()).c.status, Status::Pass);
    cover(&mut r, ir(10, 10, 11, 11), 27);
    assert_eq!(judge(&o, &r, &lines()).c.status, Status::Fail);
}

#[test]
fn c_counts_overlapping_boxes_once_and_checks_where_the_ink_is() {
    let mut o = page();
    o.ink = vec![ir(10, 10, 20, 50), ir(15, 10, 25, 50)];
    cover(&mut o, ir(10, 10, 25, 50), 255);
    let v = judge(&o, &o, &lines());
    assert_eq!(
        v.ratios,
        vec![(0.0, 15 * 40 * 255)],
        "one box over the union"
    );
    // the reference's ink a pixel lower passes, two pixels lower fails (its sum is still close)
    let mut r = o.clone();
    r.text.fill(0);
    cover(&mut r, ir(10, 11, 25, 51), 255);
    assert_eq!(judge(&o, &r, &lines()).c.status, Status::Pass);
    let mut r = o.clone();
    r.text.fill(0);
    cover(&mut r, ir(10, 12, 25, 52), 255);
    let v = judge(&o, &r, &lines());
    assert_eq!(v.c.status, Status::Fail);
    assert!(v.c.why.starts_with("ink at"), "{}", v.c.why);
    // ink in the gap next to a neighbor's box is the neighbor's
    let mut o = page();
    o.ink = vec![ir(10, 10, 20, 50), ir(22, 10, 30, 50)];
    cover(&mut o, ir(10, 10, 20, 50), 255);
    cover(&mut o, ir(22, 10, 30, 50), 255);
    let mut r = o.clone();
    cover(&mut r, ir(21, 10, 22, 50), 128);
    assert_eq!(judge(&o, &r, &lines()).c.status, Status::Pass);
}

#[test]
fn nothing_below_where_comparing_stopped_counts_in_b_and_c() {
    let mut o = page();
    o.ink = vec![ir(10, 30, 20, 40)];
    cover(&mut o, ir(10, 30, 20, 40), 255);
    let mut r = o.clone();
    r.paras[0].glyphs = 1;
    // the cut is at the paragraph's first line, at the top: nothing is compared
    paint(&mut r, ir(0, 60, 50, 90), 0);
    r.text.fill(0);
    let v = judge(&o, &r, &lines());
    assert_eq!(
        [v.b.status, v.c.status],
        [Status::Excluded, Status::Excluded]
    );
    assert!(v.ratios.is_empty());
}

// the page with the paragraph's box (fragment 1) and its lines 10px lower, under the body's top, and the
// reference's paragraph excluded
fn lowered() -> (Page, Page) {
    let mut o = page();
    for x in &mut o.recs[1..6] {
        x.rect[1] += 10.0;
    }
    o.nontext = vec![ir(-1, -1, 101, 101)];
    let mut r = o.clone();
    r.paras[0].faces = "LastResort".into();
    (o, r)
}

#[test]
fn a_holder_moving_sideways_stops_b_and_c_at_its_top() {
    let (o, mut r) = lowered();
    // a row above the paragraph's box differs
    paint(&mut r, ir(0, 5, 100, 7), 0);
    let v = judge(&o, &r, &lines());
    assert_eq!(v.cut.as_ref().map(|c| c.y), Some(10.0));
    assert_eq!(v.b.status, Status::Fail, "the body does not move: compared");
    assert!(!v.raised_rows);
    // a body whose width its container decides narrower: A fails at its right edge, B is not raised
    r.recs[0].rect[2] = 90.0;
    let v = judge(&o, &r, &lines());
    assert!(!v.raised_rows && !v.held_right);
    assert!(v.a.why.contains("right edge"), "{}", v.a.why);
    // the body shrinks to fit the excluded paragraph: B stops at its top
    let mut o = o;
    o.recs[0].fit |= WIDTH_BY_CONTENT;
    r.recs[0].fit |= WIDTH_BY_CONTENT;
    let v = judge(&o, &r, &lines());
    assert!(v.raised_rows && v.held_right);
    assert_eq!(
        [v.a.status, v.b.status, v.c.status],
        [Status::Excluded; 3],
        "{v:?}"
    );
}

#[test]
fn a_bottom_reaching_below_the_cut_is_not_compared() {
    let (o, mut r) = lowered();
    // a fragment before the cut beside it (a table cell in the same row), taller in the reference
    let mut beside = o.clone();
    let mut cell = rec(Kind::Box, 1, 7, NONE, (0, 0), [60.0, 0.0, 40.0, 20.0]);
    cell.fit = HEIGHT_BY_CONTENT;
    beside.recs.insert(1, cell);
    r.recs.insert(1, cell);
    r.recs[1].rect[3] = 30.0;
    let v = judge(&beside, &r, &lines());
    assert_eq!(v.cut.as_ref().map(|c| c.index), Some(3));
    assert_eq!(v.a.status, Status::Excluded, "{}", v.a.why);
    assert!(v.beside_cut && !v.held_right && !v.held_bottom && !v.raised_rows);
    // its right edge is still compared
    r.recs[1].rect[2] = 45.0;
    let v = judge(&beside, &r, &lines());
    assert!(v.a.why.contains("right edge"), "{}", v.a.why);
    // its bottom is compared when its height is given
    let mut fixed = beside.clone();
    fixed.recs[1].fit = 0;
    let mut r2 = r.clone();
    r2.recs[1].fit = 0;
    r2.recs[1].rect[2] = 40.0;
    let v = judge(&fixed, &r2, &lines());
    assert!(v.a.why.contains("bottom edge"), "{}", v.a.why);
    // one reaching below the cut's top on one side only is compared
    let mut r = beside.clone();
    r.paras[0].faces = "LastResort".into();
    r.recs[1].rect[3] = 5.0;
    let v = judge(&beside, &r, &lines());
    assert!(v.a.why.contains("bottom edge"), "{}", v.a.why);
}

#[test]
fn a_fragment_below_the_cut_is_left_out_by_its_top_and_bottom_only_when_both_sides_are_there() {
    let (o, mut r) = lowered();
    // a cell beside the cut one whose content is aligned lower: its top lies below the cut's top
    let mut beside = o.clone();
    let cell = rec(Kind::Box, 1, 7, NONE, (0, 0), [60.0, 15.0, 40.0, 10.0]);
    beside.recs.insert(1, cell);
    r.recs.insert(1, cell);
    r.recs[1].rect[1] = 18.0;
    let v = judge(&beside, &r, &lines());
    assert_eq!(v.a.status, Status::Excluded, "{}", v.a.why);
    assert!(v.beside_cut);
    // its left edge is compared
    r.recs[1].rect[0] = 58.0;
    let v = judge(&beside, &r, &lines());
    assert!(v.a.why.contains("left edge"), "{}", v.a.why);
    // above the cut's top on one side: its top is compared
    r.recs[1].rect[0] = 60.0;
    r.recs[1].rect[1] = 5.0;
    let v = judge(&beside, &r, &lines());
    assert!(v.a.why.contains("top edge"), "{}", v.a.why);
}

#[test]
fn an_image_with_other_glyphs_cuts_at_its_line() {
    // a line of the paragraph holding a text run and, after it in the walk, an image box sized by its
    // alternative text (paragraph 9), whose glyphs differ
    let mut o = page();
    o.recs
        .insert(4, rec(Kind::Box, 3, 8, 9, (0, 0), [80.0, 0.0, 20.0, 20.0]));
    o.paras.push(Para {
        id: 9,
        faces: "Times-Roman".into(),
        glyphs: 1,
    });
    let mut r = o.clone();
    r.paras[1].glyphs = 2;
    // the text run after the image on the line, which the walk puts before it, moves
    r.recs[3].rect[0] = 5.0;
    let v = judge(&o, &r, &lines());
    assert_eq!(v.cut.as_ref().map(|c| (c.index, c.alt)), Some((2, true)));
    assert_eq!(v.a.status, Status::Excluded, "{}", v.a.why);
}
