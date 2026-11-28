//! A pane page under the person's input: scrolling both ways within the
//! page, a click following a link or handing it back with Command held,
//! the pointer's shape, Tab and typing into a control, keys that scroll,
//! a selection's text and a resize that keeps the place scrolled to.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use madcawl_wire::input::{Cursor, Key, mods};

use crate::serve::page::{Env, Page};

const PAGE: &str = r#"<!doctype html><style>body{margin:0}</style>
<a href="other.html" style="display:block;height:100px">Other page</a>
<p id=t style="margin:0;height:50px">select me</p>
<input style="display:block;width:200px;height:30px">
<div style="width:3000px;height:3000px">wide and tall</div>"#;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Fixture {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcs-pin-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.html"), PAGE).unwrap();
        std::fs::write(dir.join("other.html"), "<!doctype html><p>the other page").unwrap();
        Fixture(dir)
    }

    fn open(&self) -> Page {
        let mut p = Page::blank(1, (800.0, 600.0), None, 1);
        let path = self.0.join("p.html");
        p.load_file(&path, format!("file://{}", path.display()), None, std::slice::from_ref(&self.0)).unwrap();
        p
    }

    fn env(&self) -> Env<'_> {
        Env { allow: std::slice::from_ref(&self.0), net: None, uploads: &[], approve: &[], owner: 1, run: "t", script_limit: None }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn key(name: &str, text: &str) -> Key {
    Key { key: name.into(), text: text.into(), mods: 0, repeat: false }
}

#[test]
fn pane_input_scrolls_both_ways_within_the_page() {
    let f = Fixture::new();
    let mut p = f.open();
    p.scroll_by(120.0, 300.0);
    assert_eq!(p.scrolled(), (120, 300));
    p.scroll_by(-500.0, -500.0);
    assert_eq!(p.scrolled(), (0, 0));
    p.scroll_by(1e7, 1e7);
    let bottom = p.geometry().bottom();
    assert_eq!(p.scrolled(), (3000 - 800, (bottom - 600.0).round() as u32), "stopped at the far edges");
}

#[test]
fn pane_input_a_resize_keeps_the_place_scrolled_to() {
    let f = Fixture::new();
    let mut p = f.open();
    p.scroll_by(0.0, 700.0);
    p.width = 400.0;
    p.height = 300.0;
    p.doc.resize((400.0, 300.0));
    assert_eq!(p.scrolled(), (0, 700));
    assert_eq!(p.geometry().viewport.w, 400.0);
}

#[test]
fn pane_input_clicks_follow_links_or_hand_them_back() {
    let f = Fixture::new();
    let mut p = f.open();
    let other = format!("file://{}", f.0.join("other.html").display());
    assert_eq!(p.cursor_at(10.0, 10.0), Cursor::Pointer);
    assert_eq!(p.cursor_at(10.0, 160.0), Cursor::Text);
    assert_eq!(p.cursor_at(10.0, 400.0), Cursor::Default);
    assert_eq!(p.click_at(10.0, 10.0, mods::META, &f.env()), Some(other.clone()));
    assert!(p.url.ends_with("p.html"), "not followed with Command held: {}", p.url);
    assert_eq!(p.click_at(10.0, 10.0, 0, &f.env()), None);
    assert_eq!(p.url, other);
    assert!(!p.navigating(), "a file page is in by the time the click returns");
}

#[test]
fn pane_input_tab_focuses_and_keys_type_or_scroll() {
    let f = Fixture::new();
    let mut p = f.open();
    p.key_input(&key("ArrowDown", ""), &f.env());
    assert_eq!(p.scrolled(), (0, 40));
    p.key_input(&key("PageDown", ""), &f.env());
    assert_eq!(p.scrolled(), (0, 40 + 560));
    p.key_input(&key("Home", ""), &f.env());
    assert_eq!(p.scrolled(), (0, 0));
    p.key_input(&key("Tab", ""), &f.env());
    p.key_input(&key("Tab", ""), &f.env());
    let input = p.focus.expect("the input has the focus");
    assert_eq!(p.doc.dom.local_name(input), Some(madcawl_str::atom!("input")));
    for c in ["a", "b", "c"] {
        p.key_input(&key(c, c), &f.env());
    }
    p.paste("de");
    let value = p.agents.controls().and_then(|c| c.value(input)).map(str::to_owned);
    assert_eq!(value.as_deref(), Some("abcde"));
    assert_eq!(p.scrolled(), (0, 0), "typing does not scroll");
    let cmd = Key { key: "c".into(), text: "c".into(), mods: mods::META, repeat: false };
    p.key_input(&cmd, &f.env());
    let value = p.agents.controls().and_then(|c| c.value(input)).map(str::to_owned);
    assert_eq!(value.as_deref(), Some("abcde"), "a shortcut is not typed");
}

#[test]
fn pane_input_a_selection_reads_the_text_between() {
    let f = Fixture::new();
    let mut p = f.open();
    let (a, t) = (p.hit_at(10.0, 10.0).unwrap(), p.hit_at(10.0, 120.0).unwrap());
    assert_eq!(p.text_between(t, a), "Other page\nselect me");
    assert_eq!(p.text_between(t, t), "select me");
}
