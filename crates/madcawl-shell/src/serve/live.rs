//! The loaded document's script, still running: each turn of its event
//! loop takes the page's DOM, hands over the responses that came, asks
//! for the requests it made, runs its ready tasks and due timers for at
//! most a `TURN` (each task within the script time limit), and gives the
//! DOM back, which is then styled again when next read. A turn runs
//! while a wait drives the page, and, between requests, when one of its
//! responses arrives or its own work is due, but no sooner than `QUIET`
//! after the last: the session's thread sleeps on the agent's socket,
//! the page's network connection and that deadline, and nothing runs
//! otherwise. A document a script's navigation is loading is woken the
//! same way. The script ends with its document: on a new navigation or the page
//! closing its host is closed on the DOM, which stays the page's.

use std::os::fd::RawFd;
use std::time::{Duration, Instant};

use madcawl_dom::Dom;
use madcawl_net::wire::Frame;

use super::loader::{Loader, Stage};
use super::net::NetConn;
use super::page::{Env, Page};
use super::scripts::Scripting;

/// How long a turn between requests reads what has arrived.
const PEEK: Duration = Duration::from_millis(1);
/// The shortest read between two turns of a page's scripts.
const MIN_READ: Duration = Duration::from_millis(1);
/// How long one turn of a page's script takes tasks: past it the turn
/// ends after the task running, so a page busy with tasks still has its
/// agent's requests read.
pub(crate) const TURN: Duration = Duration::from_millis(50);
/// Between requests, the shortest time from one turn of a page's
/// script to the next its own tasks and timers wake.
const QUIET: Duration = Duration::from_secs(1);

impl Loader {
    /// One turn of the loaded document's script on `dom`, while nothing
    /// else is loading; whether it ran tasks.
    pub(crate) fn live_turn(&mut self, conn: &mut NetConn, dom: &mut Dom) -> std::io::Result<bool> {
        if !matches!(self.stage, Stage::Idle) {
            return Ok(false);
        }
        let until = self.turn_end();
        let Some(s) = self.live.as_mut() else { return Ok(false) };
        s.page.swap_dom(dom);
        let base = s.url.clone();
        let r = s.advance(conn, &base, &mut self.inflight, until);
        s.page.swap_dom(dom);
        self.script_notes.extend(s.page.take_notes());
        s.navigation = s.page.take_navigation().or(s.navigation.take());
        r?;
        let ran = s.ran > 0;
        self.live_ran |= ran;
        Ok(ran)
    }

    /// When the current turn of a page's script stops taking tasks.
    pub(crate) fn turn_end(&self) -> Instant {
        self.turn_end.expect("a turn under pump")
    }

    /// Until `deadline`, or until the page's scripts have work but at
    /// least `MIN_READ`: a busy page still has its fetches read.
    pub(crate) fn read_until(&self, deadline: Instant) -> Instant {
        let s = match (&self.stage, &self.live) {
            (Stage::Scripts(s), _) | (Stage::Idle, Some(s)) => s,
            _ => return deadline,
        };
        s.due().map_or(deadline, |d| deadline.min(Instant::now() + d.max(MIN_READ)))
    }

    /// Whether the running script has work before `deadline`: a task
    /// ready, or a timer due.
    pub(crate) fn live_due(&self, deadline: Instant) -> bool {
        self.live.as_ref().and_then(|s| s.due()).is_some_and(|d| Instant::now() + d < deadline)
    }
}

/// When `s`'s own work is due between requests: not before its quiet
/// time ends.
fn quiet_due(s: &Scripting) -> Option<Duration> {
    let quiet = s.quiet_until.map_or(Duration::ZERO, |t| t.saturating_duration_since(Instant::now()));
    s.due().map(|d| d.max(quiet))
}

impl NetConn {
    /// A whole frame was read off the connection and not taken yet: a
    /// wait on the descriptor would not see it.
    pub fn has_frame(&self) -> bool {
        !self.buf.is_empty() && Frame::decode(&self.buf).is_ok()
    }

    /// The connection's descriptor, for waiting on it with others.
    pub fn fd(&self) -> std::os::fd::RawFd {
        std::os::fd::AsRawFd::as_raw_fd(&self.s)
    }
}

impl Page {
    /// The running script ends, a new document coming or the page
    /// closing: its host is closed on the page's DOM, which stays the
    /// page's document until a new one commits, readable as script left
    /// it, and every request the old document made is let go.
    pub(crate) fn retire_scripts(&mut self) {
        if let Some(s) = self.loader.live.take() {
            self.loader.drop_requests_of(&s, &mut self.log);
            s.close(&mut self.doc.dom);
            self.loader.live_ran = false;
            self.doc.mark_stale();
        }
        self.loader.drop_script_responses();
    }

    /// When the running script next has work, and the network connection
    /// whose responses it waits on; `None` without one.
    pub(crate) fn script_wake(&self) -> Option<(Option<Duration>, Option<RawFd>)> {
        if self.script_navs > 0 && !matches!(self.loader.stage, Stage::Idle) {
            return Some(self.script_load_wake());
        }
        let s = self.loader.live.as_ref().filter(|_| matches!(self.loader.stage, Stage::Idle))?;
        let waiting = !self.loader.is_idle();
        let conn = self.conn.as_ref().filter(|_| waiting);
        let due = if conn.is_some_and(NetConn::has_frame) { Some(Duration::ZERO) } else { quiet_due(s) };
        Some((due, conn.map(NetConn::fd)))
    }

    /// The wake of a load script started, which goes on between
    /// requests as the document it left would have: when its responses
    /// arrive, and, once its scripts run, when their timers are due, no
    /// sooner than `QUIET` after the last turn.
    fn script_load_wake(&self) -> (Option<Duration>, Option<RawFd>) {
        let conn = self.conn.as_ref();
        let due = match &self.loader.stage {
            _ if conn.is_some_and(NetConn::has_frame) => Some(Duration::ZERO),
            Stage::Scripts(s) => quiet_due(s),
            _ => None,
        };
        (due, conn.map(NetConn::fd))
    }

    /// A turn of the running script, or of the load a script started:
    /// what is due and what has arrived, without waiting for more.
    pub(crate) fn peek_scripts(&mut self, env: &Env) {
        let script_load = self.script_navs > 0 && !matches!(self.loader.stage, Stage::Idle);
        if self.loader.live.is_some() || script_load {
            let _ = self.settle(Instant::now() + PEEK, env);
        }
    }

    /// A turn of the running script between requests, for its whole
    /// `TURN`; its own work wakes it next no sooner than `QUIET` later.
    pub(crate) fn run_scripts(&mut self, env: &Env) {
        self.loader.background = true;
        self.peek_scripts(env);
        self.loader.background = false;
        let quiet = Some(Instant::now() + QUIET);
        if let Stage::Scripts(s) = &mut self.loader.stage {
            s.quiet_until = quiet;
        }
        if let Some(s) = self.loader.live.as_mut() {
            s.quiet_until = quiet;
        }
    }

    /// The page's pane was shown or hidden: hidden, the animation frames
    /// of its script, and of a document still loading, stop.
    pub(crate) fn set_shown(&mut self, shown: bool) {
        if self.frames_stopped == !shown {
            return;
        }
        self.frames_stopped = !shown;
        if let Stage::Scripts(s) = &mut self.loader.stage {
            s.page.set_frames_stopped(!shown);
        }
        if let Some(s) = self.loader.live.as_mut() {
            s.page.set_frames_stopped(!shown);
        }
    }

    /// The viewport changed to `size`: the script, and that of a document
    /// still loading, evaluate media queries against it.
    pub(crate) fn resize_scripts(&mut self, size: (f32, f32)) {
        if let Stage::Scripts(s) = &mut self.loader.stage {
            s.page.resize(size);
        }
        if let Some(s) = self.loader.live.as_mut() {
            s.page.resize(size);
        }
    }

    /// Mark the document stale once a turn ran tasks on it.
    pub(crate) fn after_scripts(&mut self) {
        if std::mem::take(&mut self.loader.live_ran) {
            self.doc.mark_stale();
        }
    }
}
