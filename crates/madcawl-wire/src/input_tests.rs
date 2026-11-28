use super::*;

fn trip(f: &Frame) -> Frame {
    let mut b = Vec::new();
    f.encode(&mut b);
    Frame::decode(&b).unwrap().0
}

#[test]
fn input_frames_round_trip() {
    for s in [Scroll { dx: 0, dy: 4000 }, Scroll { dx: -1250, dy: -1 }, Scroll { dx: MAX_PX, dy: -MAX_PX }] {
        assert_eq!(Scroll::from_frame(&trip(&s.frame())), Ok(s));
    }
    for action in [Action::Down, Action::Up, Action::Move] {
        let p = Pointer { action, x: 12_345, y: -7, button: 0, mods: mods::META | mods::SHIFT };
        assert_eq!(Pointer::from_frame(&trip(&p.frame())), Ok(p));
    }
    let k = Key { key: "ArrowDown".into(), text: String::new(), mods: 0, repeat: true };
    assert_eq!(Key::from_frame(&trip(&k.frame())), Ok(k));
    let k = Key { key: "é".into(), text: "é".into(), mods: mods::ALT, repeat: false };
    assert_eq!(Key::from_frame(&trip(&k.frame())), Ok(k));
    assert_eq!(visible_of(&trip(&visible(false))), Ok(false));
    assert_eq!(visible_of(&trip(&visible(true))), Ok(true));
    assert_eq!(copied_of(&trip(&copied(7, "two\nlines"))), Ok((7, "two\nlines".into())));
    assert_eq!(copy_seq(&trip(&copy(7))), Ok(7));
    assert_eq!(paste_text(&trip(&paste("pasted"))), Ok("pasted".into()));
    for c in [Cursor::Default, Cursor::Pointer, Cursor::Text] {
        assert_eq!(cursor_of(&trip(&cursor(c))), Ok(c));
    }
    assert_eq!(open_url(&trip(&open("https://example.com/a"))), Ok("https://example.com/a".into()));
    assert_eq!(trip(&copy(1)).kind, kind::COPY);
}

#[test]
fn input_frames_out_of_range_are_refused() {
    let big = Frame::new(kind::SCROLL).num(tag::DX, zigzag(MAX_PX) + 2).num(tag::DY, 0);
    assert_eq!(Scroll::from_frame(&big), Err(Bad::Value(tag::DX)));
    assert_eq!(Scroll::from_frame(&Frame::new(kind::SCROLL).num(tag::DX, 0)), Err(Bad::Missing(tag::DY)));
    let p = Pointer { action: Action::Down, x: 0, y: 0, button: 0, mods: 0 }.frame();
    let mut bad = p.clone();
    bad.fields.retain(|(t, _)| *t != tag::ACTION);
    assert_eq!(Pointer::from_frame(&bad.num(tag::ACTION, 9)), Err(Bad::Value(tag::ACTION)));
    let mut bad = p;
    bad.fields.retain(|(t, _)| *t != tag::BUTTON);
    assert_eq!(Pointer::from_frame(&bad.num(tag::BUTTON, 3)), Err(Bad::Value(tag::BUTTON)));
    let long = Key { key: "a".into(), text: "x".repeat(MAX_KEY_TEXT + 1), mods: 0, repeat: false };
    assert_eq!(Key::from_frame(&long.frame()), Err(Bad::Value(tag::TEXT)));
    let empty = Key { key: String::new(), text: String::new(), mods: 0, repeat: false };
    assert_eq!(Key::from_frame(&empty.frame()), Err(Bad::Value(tag::KEY)));
    let not_utf8 = Frame::new(kind::KEY).bytes(tag::KEY, &[0xff]).str(tag::TEXT, "").num(tag::MODS, 0);
    assert_eq!(Key::from_frame(&not_utf8), Err(Bad::Value(tag::KEY)));
    assert_eq!(visible_of(&Frame::new(kind::VISIBLE).num(tag::ON, 2)), Err(Bad::Value(tag::ON)));
    assert_eq!(cursor_of(&Frame::new(kind::CURSOR).num(tag::CURSOR, 3)), Err(Bad::Value(tag::CURSOR)));
    assert_eq!(open_url(&open("javascript:alert(1)")), Err(Bad::Value(tag::URL)));
    assert_eq!(open_url(&open(&format!("https://{}", "a".repeat(MAX_URL)))), Err(Bad::Value(tag::URL)));
    assert_eq!(visible_of(&copy(1)), Err(Bad::Kind(kind::COPY)));
    assert_eq!(copied_of(&Frame::new(kind::COPIED).str(tag::TEXT, "x")), Err(Bad::Missing(tag::SEQ)));
    assert_eq!(copy_seq(&Frame::new(kind::COPY)), Err(Bad::Missing(tag::SEQ)));
}

#[test]
fn a_version_2_commit_reads_as_scrolled_to_the_top() {
    let c = crate::display::Commit {
        epoch: 1,
        seq: 1,
        buffer: 0,
        dirty: crate::display::PxRect { x: 0, y: 0, w: 1, h: 1 },
        doc_width: 10,
        doc_height: 10,
        scroll_x: 5,
        scroll_y: 7,
    };
    let old = c.frame_for(2);
    assert!(old.field(tag::SCROLL_X).is_none() && old.field(tag::SCROLL_Y).is_none(), "a version 2 peer gets no scroll");
    let read = crate::display::Commit::from_frame(&trip(&old)).unwrap();
    assert_eq!((read.scroll_x, read.scroll_y), (0, 0));
    assert_eq!(crate::display::Commit::from_frame(&trip(&c.frame())), Ok(c));
}

#[test]
fn copied_and_pasted_text_is_cut_at_a_character_boundary() {
    assert_eq!(clip("abc", 5), "abc");
    assert_eq!(clip("aé", 2), "a", "the two-byte é does not fit");
    assert_eq!(clip("日本", 4), "日");
    let long = "é".repeat(MAX_TEXT);
    let (_, got) = copied_of(&trip(&copied(1, &long))).unwrap();
    assert!(got.len() <= MAX_TEXT && got.len() > MAX_TEXT - 2);
    assert_eq!(paste_text(&trip(&paste(&long))).unwrap(), got);
    let over = Frame::new(kind::PASTE).str(tag::TEXT, &"x".repeat(MAX_TEXT + 1));
    assert_eq!(paste_text(&over), Err(Bad::Value(tag::TEXT)));
}
