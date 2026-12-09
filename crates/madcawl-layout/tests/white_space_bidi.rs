//! White space at the end of a line and the line's direction: bidi reordering puts it at the paragraph's
//! level (UAX #9, L1), so in a right to left paragraph it goes to the line's left, while a forced break
//! after it stays at the line's right end.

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

#[test]
fn white_space_at_a_lines_end_goes_to_its_end_in_the_paragraphs_direction() {
    // bidi reordering puts trailing white space at the paragraph's level (UAX #9, L1), so in a right to
    // left paragraph it is at the line's left: hanging past the left edge at a soft wrap, and taking room
    // at the left of the rest under `pre`
    let body = format!(
        "<div style='width:100px;direction:rtl;white-space:pre-wrap'>ab<span id=w>  </span>{}</div>\
         <div style='width:100px;direction:rtl;white-space:pre'>ab<span id=p>  </span></div>\
         <div style='width:100px;direction:rtl;white-space:pre-wrap'><span id=s>ab  </span>{}</div>",
        "c".repeat(15),
        "c".repeat(15)
    );
    let r = rects(&body, &["w", "p", "s"]);
    assert!(
        near(r[0][0], 100.0 - 4.0 * CH) && near(r[0][2], 2.0 * CH),
        "{:?}",
        r[0]
    );
    assert!(
        near(r[1][0], 100.0 - 4.0 * CH) && near(r[1][2], 2.0 * CH),
        "{:?}",
        r[1]
    );
    assert!(
        near(r[2][0], 100.0 - 4.0 * CH) && near(r[2][2], 4.0 * CH),
        "{:?}",
        r[2]
    );
    // in a left to right paragraph it stays at the right
    let r = rects(
        "<div style='width:100px;white-space:pre'>ab<span id=p>  </span></div>",
        &["p"],
    );
    assert!(
        near(r[0][0], 2.0 * CH) && near(r[0][2], 2.0 * CH),
        "{:?}",
        r[0]
    );
}

#[test]
fn a_forced_break_after_moved_white_space_stays_at_the_lines_right_end() {
    // the spaces go to the left of `ab`, and the `<br>` after them to the line's right edge, so the span
    // covers the line and no more; on a line of only spaces every segment but the `<br>` moves, and the
    // spaces take the room at the line's right
    for ws in ["pre", "pre-wrap"] {
        let body = format!(
            "<div style='width:100px;direction:rtl;white-space:{ws}'><span id=b>ab  <br></span></div>\
             <div style='width:100px;direction:rtl;white-space:{ws}'><span id=o>  <br></span></div>"
        );
        let r = rects(&body, &["b", "o"]);
        assert!(
            near(r[0][0], 100.0 - 4.0 * CH) && near(r[0][2], 4.0 * CH),
            "{ws}: {:?}",
            r[0]
        );
        assert!(
            near(r[1][0], 100.0 - 2.0 * CH) && near(r[1][2], 2.0 * CH),
            "{ws}: {:?}",
            r[1]
        );
    }
}

#[test]
fn a_line_ends_after_its_last_segment_and_trailing_edges() {
    // a negative right margin on the last inline box pulls the line's end, where an out-of-flow box after
    // it is, to the left of the end of earlier text
    let body = "<div style='width:100px'>ab<span style='margin-right:-20px'>cd</span>\
         <span id=a style='position:absolute'></span></div>";
    let r = rects(body, &["a"]);
    assert!(near(r[0][0], 4.0 * CH - 20.0), "{:?}", r[0]);
}
