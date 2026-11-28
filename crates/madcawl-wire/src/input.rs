//! A display channel's input frames, from version 3: what the person
//! does to a pane (scrolling, the pointer, keys, the clipboard, whether
//! the pane is shown) and what the content process says back about it
//! (the pointer's shape, copied text, a link to open elsewhere). The
//! kinds are in `display::kind`. Positions and distances are hundredths
//! of a CSS px; a signed one is zigzag-encoded.

use crate::display::kind;
use crate::frame::Frame;
use crate::version::num32;
use crate::{Bad, tag};

/// The longest text one key may produce, bytes.
pub const MAX_KEY_TEXT: usize = 64;
/// The longest key name, bytes.
pub const MAX_KEY_NAME: usize = 32;
/// The longest URL a content process may ask the display end to open.
pub const MAX_URL: usize = 8192;
/// The largest distance or position, hundredths of a CSS px.
pub const MAX_PX: i32 = 1 << 30;
/// The longest copied or pasted text, bytes: well under a frame.
pub const MAX_TEXT: usize = 1 << 20;
/// The first display channel version that has these frames; a peer
/// agreed on an older one is sent none of them.
pub const SINCE: u32 = 3;

/// `t` cut to at most `max` bytes, at a character boundary.
pub fn clip(t: &str, max: usize) -> &str {
    if t.len() <= max {
        return t;
    }
    let mut end = max;
    while !t.is_char_boundary(end) {
        end -= 1;
    }
    &t[..end]
}

/// Modifier bits of `MODS`.
pub mod mods {
    pub const SHIFT: u32 = 1;
    pub const CONTROL: u32 = 2;
    pub const ALT: u32 = 4;
    /// Command on a Mac
    pub const META: u32 = 8;
}

fn zigzag(v: i32) -> u64 {
    (((v as i64) << 1) ^ ((v as i64) >> 63)) as u64
}

fn signed(f: &Frame, t: u8) -> Result<i32, Bad> {
    let z = f.get_num(t).ok_or(Bad::Missing(t))?;
    let v = ((z >> 1) as i64) ^ -((z & 1) as i64);
    i32::try_from(v).ok().filter(|v| v.abs() <= MAX_PX).ok_or(Bad::Value(t))
}

fn text(f: &Frame, t: u8, max: usize) -> Result<String, Bad> {
    let b = f.field(t).ok_or(Bad::Missing(t))?;
    if b.len() > max {
        return Err(Bad::Value(t));
    }
    std::str::from_utf8(b).map(str::to_owned).map_err(|_| Bad::Value(t))
}

fn expect(f: &Frame, k: u16) -> Result<(), Bad> {
    match f.kind == k {
        true => Ok(()),
        false => Err(Bad::Kind(f.kind)),
    }
}

/// Scroll the viewport by `dx`, `dy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scroll {
    pub dx: i32,
    pub dy: i32,
}

impl Scroll {
    pub fn frame(&self) -> Frame {
        Frame::new(kind::SCROLL).num(tag::DX, zigzag(self.dx)).num(tag::DY, zigzag(self.dy))
    }

    pub fn from_frame(f: &Frame) -> Result<Scroll, Bad> {
        expect(f, kind::SCROLL)?;
        Ok(Scroll { dx: signed(f, tag::DX)?, dy: signed(f, tag::DY)? })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Down = 1,
    Up = 2,
    Move = 3,
}

/// The pointer at `x`, `y` of the viewport.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pointer {
    pub action: Action,
    pub x: i32,
    pub y: i32,
    /// 0 the main button, 1 the middle, 2 the secondary
    pub button: u32,
    pub mods: u32,
}

impl Pointer {
    pub fn frame(&self) -> Frame {
        Frame::new(kind::POINTER)
            .num(tag::ACTION, self.action as u64)
            .num(tag::X, zigzag(self.x))
            .num(tag::Y, zigzag(self.y))
            .num(tag::BUTTON, self.button.into())
            .num(tag::MODS, self.mods.into())
    }

    pub fn from_frame(f: &Frame) -> Result<Pointer, Bad> {
        expect(f, kind::POINTER)?;
        let action = match num32(f, tag::ACTION)? {
            1 => Action::Down,
            2 => Action::Up,
            3 => Action::Move,
            _ => return Err(Bad::Value(tag::ACTION)),
        };
        let button = num32(f, tag::BUTTON)?;
        if button > 2 {
            return Err(Bad::Value(tag::BUTTON));
        }
        Ok(Pointer { action, x: signed(f, tag::X)?, y: signed(f, tag::Y)?, button, mods: num32(f, tag::MODS)? })
    }
}

/// A key pressed: its DOM `key` value ("a", "Enter", "ArrowDown") and
/// the text it produces, empty for a key that produces none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub key: String,
    pub text: String,
    pub mods: u32,
    pub repeat: bool,
}

impl Key {
    pub fn frame(&self) -> Frame {
        key(&self.key, &self.text, self.mods, self.repeat)
    }

    pub fn from_frame(f: &Frame) -> Result<Key, Bad> {
        expect(f, kind::KEY)?;
        let key = text(f, tag::KEY, MAX_KEY_NAME)?;
        if key.is_empty() {
            return Err(Bad::Value(tag::KEY));
        }
        let repeat = f.get_num(tag::REPEAT).unwrap_or(0) != 0;
        Ok(Key { key, text: text(f, tag::TEXT, MAX_KEY_TEXT)?, mods: num32(f, tag::MODS)?, repeat })
    }
}

/// A `KEY` frame from borrowed names, for a sender that keeps none.
pub fn key(key: &str, text: &str, mods: u32, repeat: bool) -> Frame {
    Frame::new(kind::KEY)
        .str(tag::KEY, key)
        .str(tag::TEXT, text)
        .num(tag::MODS, mods.into())
        .num(tag::REPEAT, repeat.into())
}

/// Whether the pane is shown: a hidden one is not drawn.
pub fn visible(on: bool) -> Frame {
    Frame::new(kind::VISIBLE).num(tag::ON, on.into())
}

pub fn visible_of(f: &Frame) -> Result<bool, Bad> {
    expect(f, kind::VISIBLE)?;
    match num32(f, tag::ON)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Bad::Value(tag::ON)),
    }
}

/// Ask for the selected text; the answer is `COPIED` with the same
/// `seq`, so the display end takes only the answer it asked for.
pub fn copy(seq: u64) -> Frame {
    Frame::new(kind::COPY).num(tag::SEQ, seq)
}

pub fn copy_seq(f: &Frame) -> Result<u64, Bad> {
    expect(f, kind::COPY)?;
    f.get_num(tag::SEQ).ok_or(Bad::Missing(tag::SEQ))
}

/// The selected text for the `COPY` numbered `seq`, empty with nothing
/// selected, cut to `MAX_TEXT`.
pub fn copied(seq: u64, text: &str) -> Frame {
    Frame::new(kind::COPIED).num(tag::SEQ, seq).str(tag::TEXT, clip(text, MAX_TEXT))
}

/// The `seq` and text of a `COPIED`.
pub fn copied_of(f: &Frame) -> Result<(u64, String), Bad> {
    expect(f, kind::COPIED)?;
    let seq = f.get_num(tag::SEQ).ok_or(Bad::Missing(tag::SEQ))?;
    Ok((seq, text(f, tag::TEXT, MAX_TEXT)?))
}

/// Text to put where typing goes, cut to `MAX_TEXT`.
pub fn paste(text: &str) -> Frame {
    Frame::new(kind::PASTE).str(tag::TEXT, clip(text, MAX_TEXT))
}

pub fn paste_text(f: &Frame) -> Result<String, Bad> {
    expect(f, kind::PASTE)?;
    text(f, tag::TEXT, MAX_TEXT)
}

/// The pointer's shape over what it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Default = 0,
    /// A link
    Pointer = 1,
    /// Text that can be typed into
    Text = 2,
}

pub fn cursor(c: Cursor) -> Frame {
    Frame::new(kind::CURSOR).num(tag::CURSOR, c as u64)
}

pub fn cursor_of(f: &Frame) -> Result<Cursor, Bad> {
    expect(f, kind::CURSOR)?;
    match num32(f, tag::CURSOR)? {
        0 => Ok(Cursor::Default),
        1 => Ok(Cursor::Pointer),
        2 => Ok(Cursor::Text),
        _ => Err(Bad::Value(tag::CURSOR)),
    }
}

/// A link the person asked to open in a pane of its own.
pub fn open(url: &str) -> Frame {
    Frame::new(kind::OPEN).str(tag::URL, url)
}

pub fn open_url(f: &Frame) -> Result<String, Bad> {
    expect(f, kind::OPEN)?;
    let u = text(f, tag::URL, MAX_URL)?;
    match u.starts_with("http://") || u.starts_with("https://") || u.starts_with("file:") {
        true => Ok(u),
        false => Err(Bad::Value(tag::URL)),
    }
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
