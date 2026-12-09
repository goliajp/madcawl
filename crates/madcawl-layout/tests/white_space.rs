//! White space at the end of a line, by `white-space` (CSS Text 3, 4.1.2 steps 3 and 4): `normal` and
//! `pre-line` remove collapsible spaces and hang the rest, `pre` keeps it, `pre-wrap` hangs it at a soft
//! wrap and, before a forced break or at the end of the block, only as far as it overflows, and
//! `break-spaces` keeps it and wraps after every space.

mod common;

use common::*;
use madcawl_layout::Layout;

// every character of Menlo 10px is 6.0205px wide
const CH: f32 = 6.0205;

fn rects(body: &str, ids: &[&str]) -> Vec<[f32; 4]> {
    let html = format!("<!doctype html><body style='margin:0;font:10px/20px Menlo'>{body}");
    let dom = parse(&html);
    let st = style(&dom);
    let mut l = Layout::new(&dom, &st, 1280.0, 800.0);
    ids.iter().map(|id| rect(&mut l, &dom, id)).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

// a float shrinks to its text, and a span ending in two spaces in a 100px box aligned right: the float's
// width, and the span's x and width
fn measure(ws: &str) -> (f32, f32, f32) {
    let body = format!(
        "<div id=f style='float:left;white-space:{ws}'>ab  </div><div style='clear:both'></div>\
         <div style='width:100px;text-align:right;white-space:{ws}'><span id=s>ab  </span></div>"
    );
    let r = rects(&body, &["f", "s"]);
    (r[0][2], r[1][0], r[1][2])
}

#[test]
fn normal_and_pre_line_hang_white_space_at_a_lines_end() {
    for ws in ["normal", "pre-line", "nowrap"] {
        let (f, x, w) = measure(ws);
        assert!(near(f, 2.0 * CH), "{ws}: float {f}");
        assert!(
            near(x + w, 100.0) && near(w, 2.0 * CH),
            "{ws}: span at {x} {w}"
        );
    }
    // a forced break after it does not keep it from hanging
    let r = rects(
        "<div style='width:100px;text-align:right'><span id=s>ab </span><br>cd</div>",
        &["s"],
    );
    assert!(
        near(r[0][0] + r[0][2], 100.0) && near(r[0][2], 2.0 * CH),
        "{:?}",
        r[0]
    );
}

#[test]
fn pre_keeps_white_space_at_a_lines_end() {
    let (f, x, w) = measure("pre");
    assert!(near(f, 4.0 * CH), "float {f}");
    assert!(near(x + w, 100.0) && near(w, 4.0 * CH), "span at {x} {w}");
    // and it overflows rather than hang: a box narrower than the text and its spaces right aligns nothing
    let r = rects(
        "<div style='width:20px;text-align:right;white-space:pre'><span id=s>ab  </span></div>",
        &["s"],
    );
    assert!(near(r[0][0], 0.0) && near(r[0][2], 4.0 * CH), "{:?}", r[0]);
}

#[test]
fn pre_wrap_hangs_white_space_unless_a_forced_break_follows() {
    // the end of the block is a forced break: there it takes room where it fits
    let (f, x, w) = measure("pre-wrap");
    assert!(near(f, 4.0 * CH), "float {f}");
    assert!(near(x + w, 100.0) && near(w, 4.0 * CH), "span at {x} {w}");
    // and hangs where it overflows
    let r = rects(
        "<div style='width:20px;text-align:right;white-space:pre-wrap'><span id=s>ab  </span></div>",
        &["s"],
    );
    assert!(near(r[0][0], 0.0), "{:?}", r[0]);
    // before a forced break it takes room where it fits
    let body = "<div id=f style='float:left;white-space:pre-wrap'>ab  \ncd</div><div style='clear:both'></div>\
         <div style='width:100px;text-align:right;white-space:pre-wrap'><span id=s>ab  </span>\ncd</div>\
         <div style='width:20px;text-align:right;white-space:pre-wrap'><span id=n>ab  </span>\ncd</div>";
    let r = rects(body, &["f", "s", "n"]);
    assert!(near(r[0][2], 4.0 * CH), "float {:?}", r[0]);
    assert!(
        near(r[1][0] + r[1][2], 100.0) && near(r[1][2], 4.0 * CH),
        "{:?}",
        r[1]
    );
    // and hangs where it overflows: the line is as wide as its box, aligned at its left
    assert!(near(r[2][0], 0.0), "{:?}", r[2]);
}

#[test]
fn pre_wrap_hangs_white_space_at_a_soft_wrap_even_where_it_fits() {
    // `ab  ` and the 15 characters after it do not fit in 100px: the line wraps after the spaces, which
    // hang though they would fit
    let body = format!(
        "<div style='width:100px;text-align:right;white-space:pre-wrap'><span id=s>ab  </span>{}</div>",
        "c".repeat(15)
    );
    // the hanging spaces are still in the span's box (8.2): it ends past the line's right edge
    let r = rects(&body, &["s"]);
    assert!(
        near(r[0][0], 100.0 - 2.0 * CH) && near(r[0][2], 4.0 * CH),
        "{:?}",
        r[0]
    );
}

#[test]
fn other_space_separators_hang_in_their_box_where_spaces_are_removed() {
    // under `normal` a trailing U+0020 is removed, a trailing U+3000 is preserved and hangs: past the
    // right edge, and inside the span
    let body = "<div style='width:100px;text-align:right'><span id=i>ab&#x3000;</span></div>\
         <div style='width:100px;text-align:right'><span id=s>ab </span></div>\
         <div id=d> &#x3000; </div>";
    let r = rects(body, &["i", "s", "d"]);
    // nor does a line of only U+3000 count as empty, as one of only spaces does
    assert_eq!(r[2][3], 20.0, "{:?}", r[2]);
    assert!(
        near(r[0][0], 100.0 - 2.0 * CH) && r[0][2] > 2.0 * CH + 1.0,
        "{:?}",
        r[0]
    );
    assert!(
        near(r[1][0], 100.0 - 2.0 * CH) && near(r[1][2], 2.0 * CH),
        "{:?}",
        r[1]
    );
}

#[test]
fn pre_wrap_hangs_a_preserved_tab_like_spaces() {
    // a tab at a soft wrap hangs: `ab` is flush with the right edge
    let body = format!(
        "<div style='width:100px;text-align:right;white-space:pre-wrap'><span id=s>ab\t</span>{}</div>\
         <div style='width:0'><div id=f style='float:left;white-space:pre-wrap'>ab\tc</div></div>\
         <div style='width:100px;text-align:right;white-space:pre'><span id=p>ab\t</span></div>",
        "c".repeat(15)
    );
    let r = rects(&body, &["s", "f", "p"]);
    assert!(
        near(r[0][0], 100.0 - 2.0 * CH) && r[0][2] > 2.0 * CH,
        "{:?}",
        r[0]
    );
    // nor does it count in the narrowest the text gets; under `pre` the tab takes room, to the tab stop
    // eight spaces from the line's start
    assert!(near(r[1][2], 2.0 * CH), "{:?}", r[1]);
    assert!(
        near(r[2][0], 100.0 - 8.0 * CH) && near(r[2][2], 8.0 * CH),
        "{:?}",
        r[2]
    );
}

#[test]
fn preserve_spaces_turns_segment_breaks_and_tabs_into_spaces() {
    let body = "<div id=n style='float:left;white-space-collapse:preserve-spaces'>ab\ncd</div>\
         <div style='clear:both'></div>\
         <div id=t style='float:left;white-space-collapse:preserve-spaces'>a\t\tb</div>";
    let r = rects(body, &["n", "t"]);
    // one line, `ab cd`
    assert!(near(r[0][2], 5.0 * CH) && r[0][3] == 20.0, "{:?}", r[0]);
    assert!(near(r[1][2], 4.0 * CH), "{:?}", r[1]);
}

#[test]
fn break_spaces_keeps_white_space_and_wraps_after_every_space() {
    let (f, x, w) = measure("break-spaces");
    assert!(near(f, 4.0 * CH), "float {f}");
    assert!(near(x + w, 100.0) && near(w, 4.0 * CH), "span at {x} {w}");
    // in 19px (three characters): `ab `, then three of the four spaces, then the last and `c`; pre-wrap
    // hangs the spaces after `ab` and gives `c` the second line
    let body = "<div id=b style='width:19px;white-space:break-spaces'>ab    c</div>\
         <div id=p style='width:19px;white-space:pre-wrap'>ab    c</div>";
    let r = rects(body, &["b", "p"]);
    assert_eq!(r[0][3], 60.0, "{:?}", r[0]);
    assert_eq!(r[1][3], 40.0, "{:?}", r[1]);
}

#[test]
fn break_spaces_keeps_the_first_space_with_the_word_before_it() {
    // no wrap comes before the first space: the narrowest a float of `ab    c` gets is `ab `, where
    // `pre-wrap` hangs the spaces and leaves `ab`
    let body = "<div style='width:0'><div id=b style='float:left;white-space:break-spaces'>ab    c</div></div>\
         <div style='width:0'><div id=p style='float:left;white-space:pre-wrap'>ab    c</div></div>";
    let r = rects(body, &["b", "p"]);
    assert!(near(r[0][2], 3.0 * CH), "{:?}", r[0]);
    assert!(near(r[1][2], 2.0 * CH), "{:?}", r[1]);
}

#[test]
fn other_space_separators_hang_but_ogham_space_mark_is_removed_where_spaces_are() {
    // U+202F is an other space separator, though not of bidi class WS: it hangs in its span under `normal`
    // (CSS Text 3, 4.1.2 step 4), where U+1680 is removed like a collapsible space (step 3) under `normal`,
    // `nowrap` and `pre-line`
    let body = |ws: &str, u: &str| {
        format!(
            "<div style='width:100px;text-align:right;white-space:{ws}'><span id=s>ab{u}</span></div>"
        )
    };
    let r = rects(&body("normal", "&#x202F;"), &["s"]);
    assert!(
        near(r[0][0], 100.0 - 2.0 * CH) && r[0][2] > 2.0 * CH + 0.05,
        "{:?}",
        r[0]
    );
    for ws in ["normal", "nowrap", "pre-line"] {
        let r = rects(&body(ws, "&#x1680;"), &["s"]);
        assert!(
            near(r[0][0], 100.0 - 2.0 * CH) && near(r[0][2], 2.0 * CH),
            "{ws}: {:?}",
            r[0]
        );
    }
    // under `pre-wrap` it is kept: at the end of the block it takes room, as it fits
    let r = rects(&body("pre-wrap", "&#x1680;"), &["s"]);
    assert!(
        near(r[0][0] + r[0][2], 100.0) && r[0][2] > 2.0 * CH + 0.05,
        "{:?}",
        r[0]
    );
}

#[test]
fn line_separator_and_form_feed_are_forced_breaks_that_take_no_room() {
    // both are of line break class BK (CSS Text 3, 5.5): under `pre` the line before them ends at the
    // right edge, and the text after them is on a line of its own
    for u in ["&#x2028;", "\u{c}"] {
        let body = format!(
            "<div style='width:100px;text-align:right;white-space:pre'><span id=s>ab{u}cd</span></div>"
        );
        let r = rects(&body, &["s"]);
        assert!(
            near(r[0][0], 100.0 - 2.0 * CH) && near(r[0][2], 2.0 * CH) && r[0][3] > 20.0,
            "{u}: {:?}",
            r[0]
        );
    }
}
