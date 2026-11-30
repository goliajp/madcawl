//! Animation frames: the callbacks `requestAnimationFrame` gives, run
//! together on a frame clock. There is no display to follow, so the
//! clock is one host timer, set only while a callback waits, the next
//! frame no sooner than the frame period after the last: a page that
//! asks for no frame is never woken for one. The period is the host's
//! setting, `DEFAULT_PERIOD` (10 frames a second) unless it says
//! otherwise; while the host has frames stopped, as for a pane no one
//! sees, callbacks wait and no timer is set. Callbacks asked for during
//! a frame run in the next one. At most `MAX_WAITING` wait at once;
//! past that `requestAnimationFrame` throws a TypeError, unless frames
//! are stopped: a page no one sees cannot tell, so the request joins a
//! waiting one of the same function and window, or the oldest waiting
//! gives way to it.

use std::collections::VecDeque;
use std::time::Duration;

use madcawl_js::{Engine, ErrorKind, Halt, Owned, Root};

use super::{NS_PER_MS, Timer, TimerKind};
use crate::convert::{arg, need, run, throw, to_uint32};
use crate::host::DomHost;

/// The frame period of a page whose host sets none: one with no display.
pub(crate) const DEFAULT_PERIOD: Duration = Duration::from_millis(100);
/// Callbacks waiting at once in one host.
pub(crate) const MAX_WAITING: usize = 4096;

pub(crate) struct FrameCallback<E: Engine> {
    id: u32,
    /// The window that asked (`frames.rs`), 0 for the top-level one.
    window: u64,
    callback: Root<E>,
}

pub(crate) struct AnimationFrames<E: Engine> {
    waiting: VecDeque<FrameCallback<E>>,
    /// The callbacks of the frame running, moved out of `waiting` at its
    /// start; empty between frames, and kept for the next one's.
    running: VecDeque<FrameCallback<E>>,
    last_id: u32,
    /// The frame clock's timer, while one is set.
    pub(crate) timer: Option<u32>,
    /// When the last frame ran.
    last_ns: Option<u64>,
    period_ns: u64,
    pub(crate) stopped: bool,
}

impl<E: Engine> AnimationFrames<E> {
    pub(crate) fn new() -> Self {
        let period_ns = DEFAULT_PERIOD.as_nanos() as u64;
        AnimationFrames { waiting: VecDeque::new(), running: VecDeque::new(), last_id: 0, timer: None, last_ns: None, period_ns, stopped: false }
    }

    /// Window `w`'s callbacks, as timers of kind `Frame` holding them:
    /// the window is gone.
    pub(crate) fn take_window(&mut self, w: u64) -> Vec<Timer<E>> {
        let mut out = Vec::new();
        for q in [&mut self.waiting, &mut self.running] {
            for _ in 0..q.len() {
                let f = q.pop_front().expect("within the length");
                match f.window == w {
                    true => out.push(f.into_timer()),
                    false => q.push_back(f),
                }
            }
        }
        out
    }

    pub(crate) fn take_all(&mut self) -> Vec<Timer<E>> {
        self.waiting.drain(..).chain(self.running.drain(..)).map(|f| f.into_timer()).collect()
    }
}

impl<E: Engine> FrameCallback<E> {
    fn into_timer(self) -> Timer<E> {
        Timer { id: self.id, handler: self.callback, args: Vec::new(), repeat: None, nesting: 0, kind: TimerKind::Frame, window: self.window }
    }
}

impl<E: Engine> DomHost<E> {
    /// The shortest time from one animation frame to the next; a frame
    /// already due is moved to match.
    pub fn set_frame_period(&mut self, e: &mut E, period: Duration) {
        self.event_loop.frames.period_ns = period.as_nanos().min(u128::from(u64::MAX)) as u64;
        if self.clear_frame_timer(e) {
            self.set_frame_timer();
        }
    }

    /// Stop animation frames, or run them again: stopped, the callbacks
    /// asked for wait, and nothing wakes the page for them.
    pub fn set_frames_stopped(&mut self, e: &mut E, stopped: bool) {
        self.event_loop.frames.stopped = stopped;
        if stopped {
            self.clear_frame_timer(e);
        } else if self.event_loop.frames.timer.is_none() && (!self.event_loop.frames.waiting.is_empty() || self.geometry.observers.render_due) {
            self.set_frame_timer();
        }
    }

    /// Takes off the frame clock's timer; whether one was set.
    fn clear_frame_timer(&mut self, e: &mut E) -> bool {
        let Some(id) = self.event_loop.frames.timer.take() else { return false };
        if let Some(t) = self.event_loop.remove_timer(id) {
            t.handler.release(e);
        }
        true
    }

    /// Ask for `callback` to run in the next frame for window `w`; its
    /// id, or `None` with `MAX_WAITING` waiting already and frames
    /// running, the callback given back.
    pub(crate) fn request_frame_of(&mut self, e: &mut E, callback: Root<E>, w: u64) -> Option<u32> {
        let f = &mut self.event_loop.frames;
        if f.waiting.len() >= MAX_WAITING {
            if !f.stopped {
                callback.release(e);
                return None;
            }
            if let Some(c) = f.waiting.iter().find(|c| c.window == w && c.callback.get() == callback.get()) {
                callback.release(e);
                return Some(c.id);
            }
            f.waiting.pop_front().expect("a full queue").callback.release(e);
        }
        // the standard's callback identifier, a counter that never goes back to 0
        f.last_id = if f.last_id == u32::MAX { 1 } else { f.last_id + 1 };
        let id = f.last_id;
        f.waiting.push_back(FrameCallback { id, window: w, callback });
        if f.timer.is_none() && !f.stopped {
            self.set_frame_timer();
        }
        Some(id)
    }

    /// Take back callback `id` window `w` asked for, waiting or due in
    /// the frame running; another window's stays.
    pub(crate) fn cancel_frame_of(&mut self, e: &mut E, id: u32, w: u64) {
        let f = &mut self.event_loop.frames;
        for q in [&mut f.waiting, &mut f.running] {
            if let Some(i) = q.iter().position(|c| c.id == id && c.window == w) {
                let c = q.remove(i).expect("a found callback");
                return c.callback.release(e);
            }
        }
    }

    pub(crate) fn set_frame_timer(&mut self) {
        let l = &mut self.event_loop;
        let now = l.now_ns();
        let due = l.frames.last_ns.map_or(now, |t| t.saturating_add(l.frames.period_ns));
        let ms = due.saturating_sub(now).div_ceil(NS_PER_MS);
        // SAFETY: undefined carries no count
        let handler = Root::new(unsafe { Owned::from_raw(E::undefined()) });
        let id = l.add_host_timer(handler, ms, TimerKind::Frame, 0);
        l.frames.timer = Some(id);
    }

    /// The frame clock's timer fired: run the callbacks waiting now, in
    /// order, each with the frame's time and `this` undefined, and
    /// followed by a checkpoint, unless one before it in the frame took
    /// it back.
    pub(super) fn run_frame(&mut self, e: &mut E) {
        let now = self.event_loop.now_ns();
        let f = &mut self.event_loop.frames;
        f.timer = None;
        f.last_ns = Some(now);
        std::mem::swap(&mut f.waiting, &mut f.running);
        let time = E::number(crate::impls::performance::coarsen(now as f64 / 1e6));
        while let Some(c) = self.event_loop.frames.running.pop_front() {
            if e.halt() == Halt::Running && self.realm_of(c.window).is_some() {
                let worker = self.workers.live.contains_key(&c.window).then_some(c.window);
                let current = worker.or(self.workers.current);
                let saved = std::mem::replace(&mut self.workers.current, current);
                let r = e.call(self, c.callback.get(), E::undefined(), &[time]);
                self.finish_task(e, r);
                self.workers.current = saved;
            }
            c.callback.release(e);
        }
        self.render_step(e);
        // a callback that asked for another frame has set the clock already
        let f = &self.event_loop.frames;
        if f.timer.is_none() && !f.stopped && (!f.waiting.is_empty() || self.geometry.observers.render_due) {
            self.set_frame_timer();
        }
    }
}

/// One of a window that is gone never runs, and is 0.
fn request_frame<E: Engine>(e: &mut E, h: &mut DomHost<E>, w: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    run(e, h, |e, h| {
        need(e, args, 1)?;
        let cb = arg::<E>(args, 0);
        if !e.is_callable(cb) {
            return Err(throw(e, ErrorKind::Type, "requestAnimationFrame takes a function"));
        }
        if !h.window_alive(w) {
            return Ok(0.0);
        }
        let cb = Root::new(e.retain(cb));
        match h.request_frame_of(e, cb, w) {
            Some(id) => Ok(f64::from(id)),
            None => Err(throw(e, ErrorKind::Type, "too many animation frame callbacks are waiting")),
        }
    })
}

fn cancel_frame<E: Engine>(e: &mut E, h: &mut DomHost<E>, w: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    run(e, h, |e, h| {
        need(e, args, 1)?;
        let id = to_uint32(e, h, arg::<E>(args, 0))?;
        h.cancel_frame_of(e, id, w);
        Ok(())
    })
}

// SAFETY: called as a host function made for E and DomHost<E>
pub(crate) unsafe extern "C" fn request_frame_abi<E: Engine>(ctx: *mut madcawl_js::Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, request_frame::<E>) }
}

// SAFETY: called as a host function made for E and DomHost<E>
pub(crate) unsafe extern "C" fn cancel_frame_abi<E: Engine>(ctx: *mut madcawl_js::Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, cancel_frame::<E>) }
}
