//! `window.matchMedia` of CSSOM View. A `MediaQueryList` keeps its query
//! list serialized and evaluates it with the cascade's evaluator against
//! the viewport the embedder gives (`DomHost::set_viewport`), as layout
//! does. A list with listeners is held, its wrapper and so its callbacks
//! with it, until its listeners are gone or its window goes, at most
//! `MAX_HELD` a window: one past those gets no `change`. A list nothing
//! listens to is neither held nor tracked, so the many a page makes and
//! drops go as soon as script lets go of them. When the viewport
//! changes, a task evaluates the held lists, in the order they were
//! first listened to, and fires `change` at each whose result flipped.

use madcawl_css::Span;
use madcawl_css::style::{Device, matches_media, serialize_media};
use madcawl_js::{Ctx, Engine, Owned, Root};
use madcawl_str::{DomString, atom};

use crate::convert::{Any, arg, dom_string, need, plain, run};
use crate::event::{EventState, Target};
use crate::event_kinds::Extra;
use crate::event_loop::Task;
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

/// The lists with listeners a window may have held at once.
pub(crate) const MAX_HELD: usize = 256;

pub(crate) struct MediaState {
    /// The window that made it, 0 for the top-level one.
    pub window: u64,
    pub media: String,
    /// Whether it matched when last evaluated for a change.
    pub matches: bool,
}

pub(crate) struct MediaLists<E: Engine> {
    pub device: Device,
    /// The lists with listeners, each by its window and its wrapper.
    held: Vec<(u64, SideRef, Root<E>)>,
    /// A task to evaluate them is queued.
    queued: bool,
}

impl<E: Engine> Default for MediaLists<E> {
    fn default() -> Self {
        MediaLists { device: Device::default(), held: Vec::new(), queued: false }
    }
}

/// Whether the serialized list `media` matches on `d`.
pub(crate) fn evaluate(media: &str, d: &Device) -> bool {
    matches_media(media, Span::new(0, media.len()), d)
}

impl<E: Engine> DomHost<E> {
    /// Evaluate media queries against `d` from now on: the viewport in
    /// CSS pixels, its scale, whether the person asked for dark colors.
    pub fn set_viewport(&mut self, d: Device) {
        if self.media.device == d {
            return;
        }
        self.media.device = d;
        self.note_render_change();
        if !self.media.held.is_empty() && !std::mem::replace(&mut self.media.queued, true) {
            self.event_loop.tasks.push_back(Task::Media);
        }
    }

    pub(crate) fn media_list(&self, r: SideRef) -> &MediaState {
        match &self.sides.get(r).data {
            SideData::MediaList(m) => m,
            _ => unreachable!("a media query list's side object"),
        }
    }

    fn media_list_mut(&mut self, r: SideRef) -> &mut MediaState {
        match &mut self.sides.get_mut(r).data {
            SideData::MediaList(m) => m,
            _ => unreachable!("a media query list's side object"),
        }
    }

    /// The listeners of `t` came or went: a media query list is held
    /// while it has some, and evaluated again as it starts to be.
    pub(crate) fn listeners_changed(&mut self, e: &mut E, t: Target) {
        let Target::Side(r) = t else { return };
        let SideData::MediaList(m) = &self.sides.get(r).data else { return };
        let (w, now) = (m.window, evaluate(&m.media, &self.media.device));
        let at = self.media.held.iter().position(|x| x.1 == r);
        match (self.side_listeners.contains_key(&r), at) {
            (true, None) if self.media.held.iter().filter(|x| x.0 == w).count() < MAX_HELD => {
                self.media_list_mut(r).matches = now;
                let v = self.wrap_side(e, r);
                self.media.held.push((w, r, Root::new(v)));
            }
            (false, Some(i)) => self.media.held.remove(i).2.release(e),
            _ => {}
        }
    }

    /// The task the viewport changing queued: `change` at each held list
    /// whose result flipped.
    pub(crate) fn media_task(&mut self, e: &mut E) {
        self.media.queued = false;
        let lists: Vec<SideRef> = self.media.held.iter().map(|x| x.1).collect();
        for r in lists {
            // a listener before it may have let it go
            if !self.media.held.iter().any(|x| x.1 == r) {
                continue;
            }
            let m = self.media_list(r);
            let now = evaluate(&m.media, &self.media.device);
            if now == m.matches {
                continue;
            }
            let media = DomString::from_wtf8(m.media.as_bytes());
            self.media_list_mut(r).matches = now;
            let mut ev = EventState::new(atom!("change"), self.now_ms());
            ev.trusted = true;
            ev.extra = Extra::Media { media, matches: now };
            let ev = self.sides.add(SideData::Event(ev));
            let _not_canceled = self.dispatch(e, ev, Target::Side(r));
        }
        // SAFETY: undefined carries no count
        self.finish_task(e, unsafe { Owned::from_raw(E::undefined()) });
    }

    /// Let go of the lists window `w` holds: it is going.
    pub(crate) fn forget_media(&mut self, e: &mut E, w: u64) {
        let (gone, kept) = std::mem::take(&mut self.media.held).into_iter().partition(|x| x.0 == w);
        self.media.held = kept;
        for (_, _, root) in gone {
            root.release(e);
        }
    }

    pub(crate) fn close_media(&mut self, e: &mut E) {
        for (_, _, root) in std::mem::take(&mut self.media.held) {
            root.release(e);
        }
    }
}

/// `matchMedia(query)` of window `w`: a new list each call, null once
/// its window is gone.
fn match_media<E: Engine>(e: &mut E, h: &mut DomHost<E>, w: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    run(e, h, |e, h| {
        need(e, args, 1)?;
        let query = dom_string(e, h, arg::<E>(args, 0))?;
        let Some(realm) = h.realm_of(w) else { return Ok(Any(plain::<E>(E::null()))) };
        let media = serialize_media(&crate::scripts::text(&query));
        let matches = evaluate(&media, &h.media.device);
        let r = h.sides.add(SideData::MediaList(Box::new(MediaState { window: w, media, matches })));
        Ok(Any(h.wrap_side_in(e, r, realm)))
    })
}

// SAFETY: called as a host function made for E and DomHost<E>
pub(crate) unsafe extern "C" fn match_media_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, match_media::<E>) }
}
