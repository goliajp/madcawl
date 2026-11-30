//! Messages between the windows of a host: `postMessage(message,
//! targetOrigin | options)` on every window and on the stand-in of one
//! of another origin (`frame_window.rs`), and `onmessage` and
//! `onmessageerror` on every window. The message is cloned into the
//! receiving window's realm as it is posted (the engine's structured
//! clone, as for a worker; a transfer list is not acted on) and
//! delivered in a task on the loop all windows share, as a MessageEvent
//! whose origin is the sender's and whose source is the sender's window
//! as the receiver reaches it; dropped then, silently, when the receiver's
//! origin is not the target origin.
//!
//! The sender is the standard's incumbent: through a stand-in, the
//! window whose script reaches it. A call on a window's own
//! `postMessage` (script that reaches it is of its origin) is taken as
//! from the top-level window, whose script is the only one that runs,
//! when that is of the receiver's origin, and as from the receiver
//! itself otherwise.
//!
//! A window has at most `MAX_PENDING` messages waiting; one posted past
//! that is dropped and noted. Nothing waits on a timer.

use std::collections::HashMap;

use alt_url::{Origin, Url};
use madcawl_js::{Bound, Ctx, Engine, ErrorKind, HostFn, Owned, Root, ValueKind};
use madcawl_str::{Atom, DomString, atom};

use crate::convert::{Thrown, arg, event_handler, need, run, throw, throw_dom};
use crate::event::Target;
use crate::event_loop::Task;
use crate::frames::same_origin;
use crate::host::DomHost;
use crate::notes::Note;
use crate::shell;

/// Messages one window may have waiting for delivery.
pub(crate) const MAX_PENDING: usize = 1024;

pub(crate) struct Messages<E: Engine> {
    /// Messages waiting for each window, those with any.
    pending: HashMap<u64, usize>,
    /// The stand-in for window `.0` that window `.1`'s script reaches,
    /// by the pair, while both live.
    pub(crate) stand_ins: HashMap<(u64, u64), Root<E>>,
}

impl<E: Engine> Messages<E> {
    pub(crate) fn new() -> Self {
        Messages { pending: HashMap::new(), stand_ins: HashMap::new() }
    }
}

/// Which origin the receiver must have.
enum Wanted {
    Any,
    /// The sender's, `"/"`
    Sender,
    Origin(Origin),
}

/// A message on its way, cloned into the receiver's realm.
pub(crate) struct Posted<E: Engine> {
    to: u64,
    from: u64,
    sender: Origin,
    wanted: Wanted,
    data: Root<E>,
}

impl<E: Engine> Posted<E> {
    pub(crate) fn release(self, e: &mut E) {
        self.data.release(e);
    }
}

/// Two window ids as one data word: a stand-in's functions carry the
/// window it stands for and the window whose script reaches it.
pub(crate) fn pack(w: u64, viewer: u64) -> u64 {
    assert!(w < 1 << 32 && viewer < 1 << 32, "window ids fit 32 bits");
    w | viewer << 32
}

pub(crate) fn unpack(data: u64) -> (u64, u64) {
    (data & 0xffff_ffff, data >> 32)
}

impl<E: Engine> DomHost<E> {
    /// Whether window `w` lives: the top-level one or a child navigable's.
    pub(crate) fn is_window(&self, w: u64) -> bool {
        w == 0 || self.frames.live.contains_key(&w)
    }

    /// Whether script of window `viewer` reaches window `w` itself: the
    /// same window, or both of one origin, an opaque one too when both
    /// have it from one window.
    pub(crate) fn reaches(&self, viewer: u64, w: u64) -> bool {
        if viewer == w || !self.is_window(viewer) || !self.is_window(w) {
            return viewer == w;
        }
        let (a, b) = (self.origin_of(viewer), self.origin_of(w));
        same_origin(&a, &b) || (!a.is_tuple() && !b.is_tuple() && self.origin_holder(viewer) == self.origin_holder(w))
    }

    /// The window whose document's origin window `w`'s document has: one
    /// loading `about:blank` or `about:srcdoc` outside a sandbox takes it
    /// from its parent.
    fn origin_holder(&self, w: u64) -> u64 {
        match self.frames.live.get(&w) {
            Some(f) if f.same_origin && !f.sandboxed && crate::frames::inherits(&f.url) => self.origin_holder(f.parent),
            _ => w,
        }
    }

    /// `postMessage`, `onmessage` and `onmessageerror` of window `w` on
    /// its global of `realm`.
    pub(crate) fn install_messaging(&mut self, e: &mut E, realm: E::Realm, global: E::Value, w: u64) {
        let post = self.window_fn(e, realm, "postMessage", 1, post_abi::<E>, w);
        crate::window::put(e, self, global, "postMessage", post.get());
        e.release(post);
        for (name, get, set) in [("onmessage", handler_abi::<E, 0> as HostFn, set_handler_abi::<E, 0> as HostFn), ("onmessageerror", handler_abi::<E, 1>, set_handler_abi::<E, 1>)] {
            let get = self.window_fn(e, realm, name, 0, get, w);
            let set = self.window_fn(e, realm, name, 1, set, w);
            let ok = e.define_accessor(realm, global, name, get.get(), set.get(), false);
            assert!(ok, "defining {name} on a window's global");
            e.release(get);
            e.release(set);
        }
    }

    pub(crate) fn window_fn(&mut self, e: &mut E, realm: E::Realm, name: &'static str, length: u8, f: HostFn, data: u64) -> Owned<E::Value> {
        // SAFETY: every function given here reads its context as E and DomHost<E>
        let bound = unsafe { Bound::<HostFn, E, DomHost<E>>::host_fn(f) };
        e.new_function(realm, name, length, bound, data)
    }

    /// `postMessage` to window `to` from window `from` with `args`.
    pub(crate) fn post_message(&mut self, e: &mut E, to: u64, from: u64, args: &[E::Value]) -> Result<(), Thrown> {
        need(e, args, 1)?;
        let wanted = self.wanted(e, args)?;
        if !self.is_window(to) || !self.is_window(from) {
            return Ok(());
        }
        let realm = self.realm_of(to).expect("a live window");
        // taken before the clone: a getter the clone runs may remove either window
        let sender = self.origin_of(from);
        let data = Root::new(self.clone_into(e, realm, arg::<E>(args, 0))?);
        if !self.is_window(to) || !self.is_window(from) {
            data.release(e);
            return Ok(());
        }
        let n = self.frames.messages.pending.entry(to).or_insert(0);
        if *n == MAX_PENDING {
            data.release(e);
            self.note(Note::MessageLimit);
            return Ok(());
        }
        *n += 1;
        let p = Posted { to, from, sender, wanted, data };
        self.event_loop.tasks.push_back(Task::Message(Box::new(p)));
        Ok(())
    }

    /// The target origin of `postMessage(message, targetOrigin)` or of
    /// `postMessage(message, options)`, its `"/"` by default.
    fn wanted(&mut self, e: &mut E, args: &[E::Value]) -> Result<Wanted, Thrown> {
        let v = arg::<E>(args, 1);
        let s = match e.kind(v) {
            _ if args.len() < 2 => "/".to_owned(),
            _ if args.len() > 2 => crate::args::usv_string(e, self, v)?,
            ValueKind::Undefined | ValueKind::Null | ValueKind::Object | ValueKind::Function => {
                let d = crate::dict::dictionary(e, v, "the options")?;
                let s = match d {
                    Some(d) => crate::dict::convert(e, self, d, "targetOrigin", |e, h, v| crate::args::usv_string(e, h, v))?,
                    None => None,
                };
                s.unwrap_or_else(|| "/".to_owned())
            }
            ValueKind::Symbol => return Err(throw(e, ErrorKind::Type, "a symbol is not a target origin")),
            _ => crate::args::usv_string(e, self, v)?,
        };
        match s.as_str() {
            "*" => Ok(Wanted::Any),
            "/" => Ok(Wanted::Sender),
            _ => match Url::parse(&s) {
                Ok(u) => Ok(Wanted::Origin(u.origin())),
                Err(_) => Err(throw_dom(e, self, "SyntaxError", "the target origin is not a URL")),
            },
        }
    }

    /// Deliver a message, unless its receiver went or is not of the
    /// origin it was meant for.
    pub(crate) fn message_task(&mut self, e: &mut E, p: Posted<E>) {
        if let Some(n) = self.frames.messages.pending.get_mut(&p.to) {
            *n -= 1;
            if *n == 0 {
                self.frames.messages.pending.remove(&p.to);
            }
        }
        let to_origin = self.is_window(p.to).then(|| self.origin_of(p.to));
        let deliver = match (&to_origin, &p.wanted) {
            (None, _) => false,
            (Some(_), Wanted::Any) => true,
            (Some(o), Wanted::Sender) => self.reaches(p.from, p.to) || same_origin(&p.sender, o),
            (Some(o), Wanted::Origin(want)) => same_origin(want, o),
        };
        if deliver {
            let origin = DomString::from_wtf8(p.sender.ascii_serialization().as_bytes());
            self.deliver_message(e, Target::Window(p.to), p.data.get(), origin, Some((p.from, p.to)));
        }
        p.release(e);
    }

    /// Window `w` as script of window `viewer` reaches it: itself, or the
    /// stand-in when it is of another origin; null once either is gone.
    pub(crate) fn window_seen_by(&mut self, e: &mut E, w: u64, viewer: u64) -> Owned<E::Value> {
        match () {
            _ if !self.is_window(w) || !self.is_window(viewer) => crate::convert::plain::<E>(E::null()),
            _ if self.reaches(viewer, w) => self.window_value(e, w),
            _ => self.stand_in(e, w, viewer),
        }
    }

    /// Let go of the stand-ins for window `w` and those its script reached.
    pub(crate) fn drop_stand_ins(&mut self, e: &mut E, w: u64) {
        let gone: Vec<(u64, u64)> = self.frames.messages.stand_ins.keys().filter(|&&(a, b)| a == w || b == w).copied().collect();
        for k in gone {
            let s = self.frames.messages.stand_ins.remove(&k).expect("listed");
            s.release(e);
        }
    }
}

fn handler_type(i: usize) -> Atom {
    [atom!("message"), atom!("messageerror")][i]
}

/// A window's own `postMessage`.
fn post<E: Engine>(e: &mut E, h: &mut DomHost<E>, w: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    let from = if h.reaches(0, w) { 0 } else { w };
    run(e, h, |e, h| h.post_message(e, w, from, args))
}

/// `postMessage` of a stand-in, from the window whose script reaches it.
pub(crate) fn stand_in_post<E: Engine>(e: &mut E, h: &mut DomHost<E>, data: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    let (w, viewer) = unpack(data);
    run(e, h, |e, h| h.post_message(e, w, viewer, args))
}

fn handler<E: Engine, const I: usize>(e: &mut E, h: &mut DomHost<E>, w: u64, _: E::Value, _: &[E::Value]) -> Owned<E::Value> {
    h.event_handler(e, Target::Window(w), handler_type(I))
}

fn set_handler<E: Engine, const I: usize>(e: &mut E, h: &mut DomHost<E>, w: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    run(e, h, |e, h| {
        if h.is_window(w) {
            let v = event_handler::<E>(e, arg::<E>(args, 0));
            h.set_event_handler(e, Target::Window(w), handler_type(I), v);
        }
        Ok(())
    })
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn post_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { shell::op_data(ctx, this, argv, argc, post::<E>) }
}

// SAFETY: as above
pub(crate) unsafe extern "C" fn stand_in_post_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { shell::op_data(ctx, this, argv, argc, stand_in_post::<E>) }
}

// SAFETY: as above
unsafe extern "C" fn handler_abi<E: Engine, const I: usize>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { shell::op_data(ctx, this, argv, argc, handler::<E, I>) }
}

// SAFETY: as above
unsafe extern "C" fn set_handler_abi<E: Engine, const I: usize>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { shell::op_data(ctx, this, argv, argc, set_handler::<E, I>) }
}
