//! A pane page under the display end's input, end to end: a scroll both
//! ways shows what `shot` paints of the whole page at that offset and
//! the commit says where; a hidden pane is not drawn; a new size is a new
//! surface; a click follows a link, Command and a click hands it back;
//! the pointer's shape follows what it is over; a drag selects text that
//! a copy returns.

// serving, the agent tree and the reference tests are built only over CoreText and CoreGraphics
#![cfg(all(target_os = "macos", not(feature = "own")))]

mod display_end;

use std::time::Duration;

use madcawl_wire::Frame;
use madcawl_wire::display::{Commit, kind, released};
use madcawl_wire::input::{self, Action, Cursor, Pointer, Scroll, mods};
use display_end::{Host, Link, Pane, attach, display_end, open_pane, open_pane_at, png};

const EXE: &str = env!("CARGO_BIN_EXE_madcawl-shell");

const TALL: &str = r#"<!doctype html><style>body{margin:0} div{width:900px;height:300px;font:20px sans-serif}</style>
<a href="page.html" style="display:block;width:900px;height:100px;background:rgb(10,120,250)">To the first page</a>
<p style="margin:0;width:900px;height:40px">pick these words</p>
<div style="background:rgb(250,200,0)">yellow band</div>
<div style="background:rgb(20,160,60)">green band</div>
<div style="background:rgb(160,20,40)">red band</div>
<div style="background:rgb(240,240,240)">grey band</div>"#;

const SIZE: (u32, u32) = (600, 400);

fn shot(page: &std::path::Path, out: &std::path::Path, full: bool) -> png::Rgba {
    let mut c = std::process::Command::new(EXE);
    c.args(["shot", page.to_str().unwrap(), "-o", out.to_str().unwrap(), "--scale", "1"]);
    if full {
        c.arg("--full");
    }
    let r = c.output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    png::decode(&std::fs::read(out).unwrap())
}

/// How many pixels of the commit's buffer differ from `want` at `at`.
fn differ(pane: &Pane, c: &Commit, want: &png::Rgba, at: (usize, usize)) -> usize {
    let mut n = 0;
    for y in 0..SIZE.1 as usize {
        for x in 0..SIZE.0 as usize {
            let [b, g, r, a] = pane.pixel(c.buffer as usize, x, y);
            n += usize::from([r, g, b, a] != want.px[(y + at.1) * want.width + x + at.0]);
        }
    }
    n
}

fn open(name: &str) -> (Host, Link, Pane, Commit) {
    let h = Host::start(name, &[]);
    std::fs::write(h.dir.join("tall.html"), TALL).unwrap();
    let mut d = display_end(&h);
    let (_, ch) = open_pane(&mut d, &h.dir.join("tall.html").display().to_string(), SIZE, 100);
    let mut pane = attach(ch, SIZE, 100, 2);
    let c = pane.commit(None);
    (h, d, pane, c)
}

fn pointer(pane: &Pane, action: Action, (x, y): (i32, i32), mods: u32) {
    pane.ch.send(&Pointer { action, x: x * 100, y: y * 100, button: 0, mods }.frame());
}

/// The next frame of `kind`, passing over the others.
fn next_of(pane: &mut Pane, k: u16) -> Frame {
    loop {
        let f = pane.ch.next();
        if f.kind == k {
            return f;
        }
    }
}

fn quiet(pane: &mut Pane) -> bool {
    pane.ch.s.set_read_timeout(Some(Duration::from_millis(400))).unwrap();
    let mut b = [0u8; 16];
    let r = std::io::Read::read(&mut pane.ch.s, &mut b);
    pane.ch.s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    r.is_err()
}

#[test]
fn a_scrolled_pane_shows_what_shot_paints_at_that_offset() {
    let (h, _d, mut pane, first) = open("scroll");
    assert_eq!((first.scroll_x, first.scroll_y), (0, 0));
    let whole = shot(&h.dir.join("tall.html"), &h.dir.join("whole.png"), true);
    assert_eq!(differ(&pane, &first, &whole, (0, 0)), 0, "the top of the page");
    pane.ch.send(&Scroll { dx: 0, dy: 31_000 }.frame());
    let c = pane.commit(Some(first.buffer));
    assert_eq!((c.scroll_x, c.scroll_y), (0, 310));
    assert_eq!(differ(&pane, &c, &whole, (0, 310)), 0, "scrolled down 310 px");
    pane.ch.send(&released(first.seq));
    pane.ch.send(&Scroll { dx: 15_000, dy: -10_000 }.frame());
    let d = pane.commit(Some(c.buffer));
    assert_eq!((d.scroll_x, d.scroll_y), (150, 210));
    assert_eq!(differ(&pane, &d, &whole, (150, 210)), 0, "across 150 px, up 100 px");
}

#[test]
fn a_hidden_pane_is_not_drawn_until_shown() {
    let (_h, _d, mut pane, first) = open("hidden");
    pane.ch.send(&input::visible(false));
    pane.ch.send(&Scroll { dx: 0, dy: 5_000 }.frame());
    assert!(quiet(&mut pane), "nothing drawn while hidden");
    pane.ch.send(&input::visible(true));
    let c = pane.commit(Some(first.buffer));
    assert_eq!(c.scroll_y, 50);
    assert!(c.seq > first.seq);
}

#[test]
fn a_new_size_is_a_new_surface() {
    let (_h, _d, pane, first) = open("resize");
    let mut small = attach(pane.ch, (300, 200), 100, 2);
    small.last = first.seq;
    let c = small.commit(None);
    assert_eq!((c.dirty.w, c.dirty.h, c.doc_width), (300, 200, 300));
}

#[test]
fn a_click_follows_a_link_and_command_hands_it_back() {
    let (h, _d, mut pane, first) = open("click");
    pointer(&pane, Action::Move, (20, 20), 0);
    assert_eq!(input::cursor_of(&next_of(&mut pane, kind::CURSOR)), Ok(Cursor::Pointer));
    pointer(&pane, Action::Move, (20, 120), 0);
    assert_eq!(input::cursor_of(&next_of(&mut pane, kind::CURSOR)), Ok(Cursor::Default));
    pointer(&pane, Action::Down, (20, 20), mods::META);
    // a display end may not know the modifiers at the release
    pointer(&pane, Action::Up, (20, 20), 0);
    let url = input::open_url(&next_of(&mut pane, kind::OPEN)).unwrap();
    assert_eq!(url, format!("file://{}", h.dir.join("page.html").display()));
    let held = pane.commit(Some(first.buffer));
    pane.ch.send(&released(first.seq));
    pointer(&pane, Action::Down, (20, 20), 0);
    pointer(&pane, Action::Up, (21, 20), 0);
    let c = pane.commit(Some(held.buffer));
    let want = shot(&h.dir.join("page.html"), &h.dir.join("page.png"), false);
    assert_eq!(differ(&pane, &c, &want, (0, 0)), 0, "the first page, followed to");
}

#[test]
fn a_drag_selects_what_a_copy_returns() {
    let (_h, _d, mut pane, _) = open("copy");
    pointer(&pane, Action::Down, (20, 20), 0);
    pointer(&pane, Action::Move, (60, 110), 0);
    pointer(&pane, Action::Up, (60, 110), 0);
    pane.ch.send(&input::copy(41));
    let (seq, text) = input::copied_of(&next_of(&mut pane, kind::COPIED)).unwrap();
    assert_eq!((seq, text.as_str()), (41, "To the first page\npick these words"), "the answer names the copy it answers");
}

#[test]
fn a_version_2_display_end_is_sent_nothing_it_does_not_know() {
    let h = Host::start("v2", &[]);
    std::fs::write(h.dir.join("tall.html"), TALL).unwrap();
    let mut d = display_end(&h);
    let url = h.dir.join("tall.html").display().to_string();
    let (_, ch, version) = open_pane_at(&mut d, &url, SIZE, 100, madcawl_wire::Range::new(2, 2));
    assert_eq!(version, Some(2));
    let mut pane = attach(ch, SIZE, 100, 2);
    let f = pane.ch.next();
    assert_eq!(f.kind, kind::COMMIT);
    assert!(f.field(madcawl_wire::tag::SCROLL_X).is_none() && f.field(madcawl_wire::tag::SCROLL_Y).is_none());
    pointer(&pane, Action::Move, (20, 20), 0);
    pane.ch.send(&input::copy(1));
    assert!(quiet(&mut pane), "no pointer shape and no copied text for a version 2 peer");
}
