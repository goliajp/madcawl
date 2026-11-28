//! What a person does to a pane page, as its display channel brings it:
//! scrolling the viewport, the pointer over and clicking what is there,
//! keys to the page's script and then to the focused control or the
//! viewport, a selection made by dragging, and pasted text. Points are
//! CSS px of the viewport. What the agent actions check before they act
//! (the target shown, enabled, not covered) is not checked here: the
//! person sees the page and clicks what is on top.

use std::os::fd::RawFd;
use std::time::{Duration, Instant};

use madcawl_agent::activate::{Activation, activation, is_editable};
use madcawl_dom::{NodeId, NodeKind};
use madcawl_str::atom;
use madcawl_wire::input::{Cursor, Key, mods};

use super::page::{Env, Page};

/// How long the display loop follows a navigation in flight before it
/// draws the page as it is and stops waking for it.
pub(crate) const NAV_WAIT: Duration = Duration::from_secs(15);
/// How long one step of a navigation reads what has arrived.
const NAV_PEEK: Duration = Duration::from_millis(5);
/// How soon a navigation waiting on no response (its scripts or styles
/// to run) is stepped again.
const NAV_STEP: Duration = Duration::from_millis(50);
/// How far an arrow key scrolls, CSS px.
const LINE: f32 = 40.0;
/// What a page scroll keeps of the screen before, CSS px.
const OVERLAP: f32 = 40.0;

fn focusable(dom: &madcawl_dom::Dom, n: NodeId) -> bool {
    [atom!("input"), atom!("select"), atom!("textarea"), atom!("button"), atom!("a")].iter().any(|&a| dom.local_name(n) == Some(a))
}

impl Page {
    pub(crate) fn scroll_by(&mut self, dx: f32, dy: f32) {
        let g = self.geometry();
        let (x, y) = (g.viewport.x + dx, g.viewport.y + dy);
        g.scroll_x_to(x);
        g.scroll_to(y);
    }

    /// Where the viewport is scrolled to, whole CSS px.
    pub(crate) fn scrolled(&mut self) -> (u32, u32) {
        let v = self.geometry().viewport;
        (v.x.round() as u32, v.y.round() as u32)
    }

    /// What is painted topmost at a point of the viewport.
    pub(crate) fn hit_at(&mut self, x: f32, y: f32) -> Option<NodeId> {
        let g = self.geometry();
        let v = g.viewport;
        g.hit(v.x + x, v.y + y)
    }

    pub(crate) fn cursor_at(&mut self, x: f32, y: f32) -> Cursor {
        let Some(n) = self.hit_at(x, y) else { return Cursor::Default };
        let dom = &self.doc.dom;
        match activation(dom, n) {
            Activation::Follow(_) => Cursor::Pointer,
            _ if is_editable(dom, n) => Cursor::Text,
            _ => Cursor::Default,
        }
    }

    /// A click at a point of the viewport. With Command held a link is
    /// not followed: where it leads comes back, to open in a pane of its
    /// own.
    pub(crate) fn click_at(&mut self, x: f32, y: f32, held: u32, env: &Env) -> Option<String> {
        let hit = self.hit_at(x, y)?;
        if held & mods::META != 0
            && let Activation::Follow(a) = activation(&self.doc.dom, hit)
        {
            return self.link_target(a).ok().map(|u| u.as_str().to_owned());
        }
        let _ = self.activate(hit, env);
        None
    }

    /// A navigation is in flight: the display loop follows it without
    /// blocking and draws once it ends.
    pub(crate) fn navigating(&self) -> bool {
        !self.loader.is_idle()
    }

    /// What the display loop waits on while a navigation is in flight:
    /// the network connection while a response is owed, else a step a
    /// little later.
    pub(crate) fn navigation_wake(&self) -> (Option<RawFd>, Option<Duration>) {
        let owed = self.loader.awaits_response();
        match self.conn.as_ref() {
            Some(c) if c.has_frame() => (None, Some(Duration::ZERO)),
            Some(c) if owed => (Some(c.fd()), None),
            _ => (None, Some(NAV_STEP)),
        }
    }

    /// One step of the navigation in flight: what has arrived, read
    /// without waiting for more.
    pub(crate) fn navigation_step(&mut self, env: &Env) {
        let _ = self.settle(Instant::now() + NAV_PEEK, env);
    }

    /// A key: to the page's script first, then what the key does here.
    pub(crate) fn key_input(&mut self, k: &Key, env: &Env) {
        self.fire_key();
        let typing = k.mods & (mods::META | mods::CONTROL) == 0 && !k.text.is_empty() && !k.text.chars().any(char::is_control);
        let editable = self.focus.is_some_and(|n| is_editable(&self.doc.dom, n));
        if editable && typing {
            let _ = self.type_text(None, &k.text);
            return;
        }
        let page = self.geometry().viewport.h - OVERLAP;
        match k.key.as_str() {
            "Tab" => self.focus_next(),
            "Enter" | "Backspace" | " " if self.focus.is_some() => {
                let _ = self.press(None, &k.key, env);
            }
            "ArrowDown" => self.scroll_by(0.0, LINE),
            "ArrowUp" => self.scroll_by(0.0, -LINE),
            "ArrowRight" => self.scroll_by(LINE, 0.0),
            "ArrowLeft" => self.scroll_by(-LINE, 0.0),
            "PageDown" | " " => self.scroll_by(0.0, page),
            "PageUp" => self.scroll_by(0.0, -page),
            "Home" => self.scroll_by(0.0, f32::MIN),
            "End" => self.scroll_by(0.0, f32::MAX / 4.0),
            _ => {}
        }
    }

    /// `keydown` and `keyup` at the focused control or the document,
    /// when the document's script runs.
    fn fire_key(&mut self) {
        let target = self.focus.unwrap_or(self.doc.dom.document());
        let Some(s) = self.loader.live.as_mut() else { return };
        s.page.swap_dom(&mut self.doc.dom);
        s.page.key(target);
        s.page.swap_dom(&mut self.doc.dom);
        self.doc.mark_stale();
    }

    /// The focus to the next control shown after the focused one, or the
    /// first with none focused; it stays where it is past the last.
    fn focus_next(&mut self) {
        self.geometry();
        self.sync();
        let (dom, from) = (&self.doc.dom, self.focus);
        let mut past = from.is_none();
        let next = dom.descendants(dom.document()).find(|&c| {
            if !past {
                past = Some(c) == from;
                return false;
            }
            focusable(dom, c) && self.agents.record_of(c).is_some_and(|r| r.shown())
        });
        self.focus = next.or(self.focus);
    }

    pub(crate) fn paste(&mut self, text: &str) {
        if self.focus.is_some_and(|n| is_editable(&self.doc.dom, n)) {
            let _ = self.type_text(None, text);
        }
    }

    /// The text from node `a` through node `b` and what is inside it, in
    /// tree order whichever came first.
    pub(crate) fn text_between(&self, a: NodeId, b: NodeId) -> String {
        let dom = &self.doc.dom;
        let order: Vec<NodeId> = dom.descendants(dom.document()).collect();
        let (Some(i), Some(j)) = (order.iter().position(|&n| n == a), order.iter().position(|&n| n == b)) else {
            return String::new();
        };
        let (first, last) = (i.min(j), i.max(j));
        let end = last + dom.descendants(order[last]).count();
        let mut out = Vec::new();
        for &n in &order[first..=end] {
            if dom.kind(n) == NodeKind::Text
                && let Some(t) = dom.text(n)
            {
                t.write_wtf8(&mut out);
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }
}

#[cfg(test)]
#[path = "pane_input_tests.rs"]
mod tests;
