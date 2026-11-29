//! The person's input on a pane page's display channel, applied to the
//! page in the order it came: scrolls, the pointer, keys, copy and
//! paste. A press of the main button that comes up where it went down is
//! a click, with the modifiers held when it went down (a display end may
//! know none at the release); one that moved further is a drag, which
//! selects from what it went down on to what it is over, for a copy. The
//! pointer's shape goes back when what it is over changes it. A frame
//! that does not decode breaks the protocol and closes the channel, as
//! any other does. A navigation a click or a key starts is followed
//! without blocking the channel: the pane is drawn once it ends. While
//! the pane is hidden its page's animation frames stop, on a page that
//! comes later too, until it is shown or the channel closes.

use std::os::fd::RawFd;
use std::time::{Duration, Instant};

use madcawl_dom::NodeId;
use madcawl_wire::Frame;
use madcawl_wire::display::kind;
use madcawl_wire::input::{self, Action, Cursor, Key, Pointer, Scroll};

use super::Conn;
use super::display::Channel;
use crate::serve::page::{Env, Page};
use crate::serve::pane_input::NAV_WAIT;

/// How far the pointer moves with the button down before it is a drag,
/// CSS px.
const DRAG: f32 = 4.0;

/// The pointer between frames.
#[derive(Default)]
pub(crate) struct Press {
    /// Where the main button went down, what was there and the
    /// modifiers held
    down: Option<(f32, f32, Option<NodeId>, u32)>,
    dragged: bool,
    selection: Option<(NodeId, NodeId)>,
    shape: Option<Cursor>,
}

/// A navigation the display loop follows.
#[derive(Default)]
pub(crate) enum Nav {
    #[default]
    None,
    Since(Instant),
    /// Followed for `NAV_WAIT`, drawn as it was then and not woken for
    GaveUp,
}

impl Conn<'_> {
    /// Applies the input the last read brought.
    pub(super) fn apply_input(&mut self) -> Result<(), String> {
        let Conn { display: Some(d), pages, shared, id, .. } = self else { return Ok(()) };
        if d.input.is_empty() {
            return Ok(());
        }
        let frames = std::mem::take(&mut d.input);
        let r = match pages.first_mut() {
            Some(p) => {
                let env = super::act::env(shared, *id);
                frames.iter().try_for_each(|f| apply(d, p, f, &env))
            }
            None => Ok(()),
        };
        d.input = frames;
        d.input.clear();
        r
    }
}

impl Conn<'_> {
    /// Draws what is owed, the page's animation frames stopped while the
    /// pane is hidden, also on a page that came after the channel said so.
    pub(super) fn draw_owed(&mut self) -> Result<(), String> {
        let (Some(d), Some(p)) = (self.display.as_mut(), self.pages.first_mut()) else { return Ok(()) };
        p.set_shown(!d.hidden);
        d.draw(p)
    }

    /// The display channel is gone: nothing will hide the pane again.
    pub(super) fn close_display(&mut self, why: &str) {
        eprintln!("madcawl-shell: session {}: the display channel closed: {why}", self.id);
        self.display = None;
        if let Some(p) = self.pages.first_mut() {
            p.set_shown(true);
        }
    }
}

impl Conn<'_> {
    /// While the pane page navigates: the descriptor and the time to wake
    /// for its next step. The pane is owed a drawing once it ends, or
    /// once it has been followed for `NAV_WAIT`; after that only the
    /// descriptor is watched.
    pub(super) fn navigation_wake(&mut self) -> Option<(Option<RawFd>, Option<Duration>)> {
        let (Some(d), Some(p)) = (self.display.as_mut(), self.pages.first()) else { return None };
        if !p.navigating() {
            d.owed |= !matches!(std::mem::take(&mut d.nav), Nav::None);
            return None;
        }
        match d.nav {
            Nav::None => d.nav = Nav::Since(Instant::now()),
            Nav::Since(t) if t.elapsed() >= NAV_WAIT => {
                d.nav = Nav::GaveUp;
                d.owed = true;
            }
            Nav::GaveUp | Nav::Since(_) => {}
        }
        let (fd, step) = p.navigation_wake();
        // past `NAV_WAIT` only a response still owed wakes it: watching the
        // descriptor costs nothing, the timed step stops
        match d.nav {
            Nav::GaveUp => fd.map(|f| (Some(f), None)),
            _ => Some((fd, step)),
        }
    }

    /// A step of the pane page's navigation.
    pub(super) fn navigation_step(&mut self) {
        let Conn { pages, shared, id, .. } = self;
        if let Some(p) = pages.first_mut() {
            p.navigation_step(&super::act::env(shared, *id));
        }
    }
}

fn bad(e: madcawl_wire::Bad) -> String {
    format!("a bad input frame: {e}")
}

fn apply(d: &mut Channel, p: &mut Page, f: &Frame, env: &Env) -> Result<(), String> {
    match f.kind {
        kind::SCROLL => {
            let s = Scroll::from_frame(f).map_err(bad)?;
            p.scroll_by(s.dx as f32 / 100.0, s.dy as f32 / 100.0);
            d.owed = true;
        }
        kind::POINTER => pointer(d, p, Pointer::from_frame(f).map_err(bad)?, env)?,
        kind::KEY => {
            p.key_input(&Key::from_frame(f).map_err(bad)?, env);
            d.owed = !p.navigating();
        }
        kind::COPY => {
            let seq = input::copy_seq(f).map_err(bad)?;
            let text = d.press.selection.map_or_else(String::new, |(a, b)| p.text_between(a, b));
            d.send_input(&input::copied(seq, &text))?;
        }
        kind::PASTE => {
            p.paste(&input::paste_text(f).map_err(bad)?);
            d.owed = true;
        }
        _ => {}
    }
    Ok(())
}

fn pointer(d: &mut Channel, p: &mut Page, e: Pointer, env: &Env) -> Result<(), String> {
    let (x, y) = (e.x as f32 / 100.0, e.y as f32 / 100.0);
    let press = &mut d.press;
    match e.action {
        Action::Down if e.button == 0 => {
            press.down = Some((x, y, p.hit_at(x, y), e.mods));
            press.dragged = false;
        }
        Action::Down => {}
        Action::Move => {
            if let Some((x0, y0, from, _)) = press.down {
                press.dragged |= (x - x0).hypot(y - y0) > DRAG;
                if press.dragged {
                    press.selection = from.zip(p.hit_at(x, y));
                }
            }
            let shape = p.cursor_at(x, y);
            if press.shape != Some(shape) {
                press.shape = Some(shape);
                d.send_input(&input::cursor(shape))?;
            }
        }
        Action::Up => {
            let Some((.., held)) = press.down.take().filter(|_| e.button == 0) else { return Ok(()) };
            if !press.dragged {
                press.selection = None;
                if let Some(url) = p.click_at(x, y, held, env) {
                    d.send_input(&input::open(&url))?;
                }
                d.owed = !p.navigating();
            }
        }
    }
    Ok(())
}
