//! A connection playing the display end: the program that shows pane
//! pages (marspot's core). Its first frame is `HELLO` with the display
//! role; once the version ranges meet, each `PANE_OPEN` opens a page in
//! a content process of its own (`proxy::Pane`) and the answer,
//! `PANE_OPENED`, carries the display channel to that process. Pane
//! pages do not close for being idle, and while a display end is
//! connected the host does not count as idle either: the connection is
//! a session, and an open session keeps the host up.
//!
//! From version 2 a pane is told of when its content process ends
//! (`PANE_LOST`) and closed when asked (`PANE_CLOSE`), and a display end
//! that hangs up leaves its panes kept for a claim (`display_keep.rs`).
//!
//! Who may play the display end is not checked beyond the socket's own
//! permission (only the user may connect).

use std::os::fd::{AsFd as _, AsRawFd as _};
use std::os::unix::net::UnixStream;
use std::io::ErrorKind;
use std::time::Duration;

use madcawl_agent::Frame;
use madcawl_wire::host::{self, PaneClaim, PaneLost, PaneOpen, PaneOpened, role};
use madcawl_wire::{Hello, Outcome, os};

#[path = "display_keep.rs"]
mod keep;

use super::log::Line;
use super::proxy::Pane;
use super::wire::{BODY_WAIT, Got, read_frame};
use super::{Shared, activation, code, error_frame};

const MSG_PEEK: i32 = 2;
#[cfg(target_os = "macos")]
const MSG_WAITALL: i32 = 0x40;
#[cfg(not(target_os = "macos"))]
const MSG_WAITALL: i32 = 0x100;

/// A frame's length and kind, all that routing reads.
const FRAME_HEAD: usize = 6;

unsafe extern "C" {
    fn recv(fd: i32, buf: *mut u8, len: usize, flags: i32) -> isize;
}

/// What a new connection is, from its first bytes.
pub(crate) enum Route {
    Display,
    Agent,
    /// Nothing came for the idle time
    Idle,
}

/// Looks at a new connection's first frame head without taking it: a
/// frame of the host's `HELLO` kind makes it the display end's. Agent
/// kinds are all below it, and the hello's fields, however many a newer
/// display end sends, are read by [`run`] from the whole frame. A head
/// that comes in pieces is waited for as a frame's rest is, unless its
/// length already makes it an error the agent path answers.
pub(crate) fn route(s: &UnixStream, idle: Duration, max: usize) -> Route {
    let mut head = [0u8; FRAME_HEAD];
    let n = match peek(s, &mut head, idle, 0) {
        Ok(n) => n,
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Route::Idle,
        Err(_) => return Route::Agent,
    };
    let len = (n >= 4).then(|| u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize);
    let n = match n {
        FRAME_HEAD => n,
        0 => return Route::Agent,
        _ if len.is_some_and(|l| !(2..=max).contains(&l)) => return Route::Agent,
        _ => peek(s, &mut head, BODY_WAIT, MSG_WAITALL).unwrap_or(0),
    };
    match n == FRAME_HEAD && u16::from_le_bytes([head[4], head[5]]) == host::kind::HELLO {
        true => Route::Display,
        false => Route::Agent,
    }
}

/// Peeks at up to `head.len()` bytes, waiting `wait` at most.
fn peek(s: &UnixStream, head: &mut [u8], wait: Duration, flags: i32) -> std::io::Result<usize> {
    s.set_read_timeout(Some(wait))?;
    loop {
        // SAFETY: `head` is writable for its length; MSG_PEEK leaves the bytes queued
        let n = unsafe { recv(s.as_raw_fd(), head.as_mut_ptr(), head.len(), MSG_PEEK | flags) };
        if n >= 0 {
            return Ok(n as usize);
        }
        let e = std::io::Error::last_os_error();
        if e.kind() != ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

fn log(shared: &Shared, id: u32, action: &str, result: &str) {
    shared.log.write(&Line { session: id, origin: "-", action, role: "", name: "", result });
}

fn send(s: &mut UnixStream, f: &Frame) -> bool {
    let mut out = Vec::new();
    f.encode(&mut out);
    std::io::Write::write_all(s, &out).is_ok()
}


/// A pane, with the display end's number for it.
pub(super) struct Held<'a> {
    pub(super) pane: Pane<'a>,
    pub(super) session: u64,
}

/// How serving a display end's connection ended.
enum Ended {
    HungUp,
    /// It broke the protocol, or could not be written to
    Broken,
    /// It claimed a pane another connection's thread keeps, which
    /// serves it from now on
    HandedOff,
}

/// Serves display end `id` on `s` until it hangs up. From version 2 its
/// panes are then kept for a claim (`keep`), and a display end that
/// claims one is served here in its place; otherwise, or once no claim
/// came in time, the panes close.
pub(crate) fn run(id: u32, shared: &Shared, mut s: UnixStream) {
    let Some(v) = hello(id, shared, &mut s) else { return };
    let mut panes: Vec<Held> = Vec::new();
    let mut next = Some((s, v, None));
    while let Some((s, v, claim)) = next.take() {
        next = match serve(id, shared, s, v, claim, &mut panes) {
            Ended::HandedOff => return log(shared, id, "display-handed-off", "ok"),
            Ended::HungUp if v >= host::KEEP_SINCE && !panes.is_empty() => keep::keep(id, shared, &mut panes),
            Ended::HungUp | Ended::Broken => None,
        };
    }
    for h in panes {
        h.pane.end();
    }
    log(shared, id, "display-end", "ok");
}

/// The version agreed in the hello, when the ranges meet.
fn hello(id: u32, shared: &Shared, s: &mut UnixStream) -> Option<u32> {
    let first = match read_frame(s, shared.config.max_request, None) {
        Got::Frame(f) => Hello::from_frame(&f).ok().filter(|h| h.role == Some(role::DISPLAY)),
        Got::TooLong(_) | Got::Bad => None,
        Got::Idle | Got::Closed => return None,
    };
    let Some(theirs) = first else {
        log(shared, id, "display-hello", "error 10");
        send(s, &error_frame(code::BAD_REQUEST, "a host hello without the display role or with bad fields"));
        return None;
    };
    let (answer, outcome) = Hello::answer(host::RANGE, &theirs);
    let sent = send(s, &answer.frame(host::kind::HELLO));
    let Outcome::Agreed(v) = outcome else {
        log(shared, id, "display-hello", &format!("refused {outcome:?}"));
        return None;
    };
    log(shared, id, "display-hello", &format!("version {v}"));
    sent.then_some(v)
}

fn serve<'a>(id: u32, shared: &'a Shared, mut s: UnixStream, v: u32, claim: Option<Frame>, panes: &mut Vec<Held<'a>>) -> Ended {
    let max = shared.config.max_request;
    if let Some(f) = claim
        && !claim_kept(&mut s, &f, panes)
    {
        return Ended::Broken;
    }
    let (mut fds, mut ready) = (Vec::new(), Vec::new());
    loop {
        fds.clear();
        fds.push(s.as_raw_fd());
        fds.extend(panes.iter().map(|h| h.pane.fd().unwrap_or(-1)));
        if activation::readable_any(&fds, &mut ready, None).is_err() {
            return Ended::HungUp;
        }
        // panes whose content process ended go first, before a request
        if !lost(&mut s, v, &ready[1..], panes) {
            return Ended::Broken;
        }
        if !ready[0] {
            continue;
        }
        let f = match read_frame(&mut s, max, None) {
            Got::Frame(f) => f,
            Got::Idle => continue,
            Got::Closed => return Ended::HungUp,
            Got::TooLong(_) | Got::Bad => {
                send(&mut s, &error_frame(code::BAD_REQUEST, "a malformed or oversized frame"));
                return Ended::Broken;
            }
        };
        let ok = match f.kind {
            host::kind::PANE_OPEN => open(id, shared, &mut s, &f, panes),
            host::kind::PANE_CLAIM if v >= host::KEEP_SINCE => match PaneClaim::from_frame(&f) {
                // a connection with no panes of its own may be handed to
                // the thread that keeps the one it claims
                Ok(c) if panes.is_empty() => match keep::hand_over(shared, c.page, s, v, f) {
                    Ok(()) => return Ended::HandedOff,
                    Err((back, f)) => {
                        s = back;
                        claim_kept(&mut s, &f, panes)
                    }
                },
                _ => claim_kept(&mut s, &f, panes),
            },
            host::kind::PANE_CLOSE if v >= host::KEEP_SINCE => {
                close(id, shared, &f, panes);
                true
            }
            k => {
                log(shared, id, &format!("display-kind-{k}"), "error 6");
                send(&mut s, &error_frame(code::UNKNOWN, "unknown request kind"))
            }
        };
        if !ok {
            return Ended::Broken;
        }
    }
}

/// Ends the panes whose content process `ready` says spoke and has
/// ended, telling a display end of version 2 or later; false once it
/// cannot be written to.
fn lost(s: &mut UnixStream, v: u32, ready: &[bool], panes: &mut Vec<Held>) -> bool {
    let mut ok = true;
    for i in (0..panes.len()).rev() {
        if !ready[i] {
            continue;
        }
        let Some(why) = panes[i].pane.spoke() else { continue };
        let h = panes.remove(i);
        if v >= host::KEEP_SINCE {
            ok &= send(s, &PaneLost { session: h.session, page: h.pane.page, why }.frame());
        }
        h.pane.end();
    }
    ok
}

/// Answers a claim of a pane this connection holds: a new display
/// channel to its content process, or a refusal. False once the display
/// end cannot be written to.
fn claim_kept(s: &mut UnixStream, f: &Frame, panes: &mut Vec<Held>) -> bool {
    let c = match PaneClaim::from_frame(f) {
        Ok(c) => c,
        Err(e) => return send(s, &error_frame(code::BAD_REQUEST, &format!("a bad claim: {e}"))),
    };
    let Some(i) = panes.iter().position(|h| h.pane.page == c.page) else {
        return send(s, &error_frame(code::NO_PAGE, &format!("the host keeps no pane p{}", c.page)));
    };
    match panes[i].pane.attach() {
        Ok(theirs) => {
            panes[i].session = c.session;
            let opened = PaneOpened { session: c.session, page: c.page, pid: panes[i].pane.pid() };
            let mut out = Vec::new();
            opened.frame().encode(&mut out);
            os::send(s, &out, &[theirs.as_fd()]).is_ok()
        }
        Err(why) => {
            panes.remove(i).pane.end();
            send(s, &error_frame(code::CRASHED, &format!("p{} could not be claimed: {why}", c.page)))
        }
    }
}

fn close(id: u32, shared: &Shared, f: &Frame, panes: &mut Vec<Held>) {
    let Ok(page) = host::pane_close_page(f) else { return };
    if let Some(i) = panes.iter().position(|h| h.pane.page == page) {
        panes.remove(i).pane.end();
        log(shared, id, "pane-close", "ok");
    }
}

/// Opens a pane and answers; false once the display end cannot be
/// written to.
fn open<'a>(id: u32, shared: &'a Shared, s: &mut UnixStream, f: &Frame, panes: &mut Vec<Held<'a>>) -> bool {
    let o = match PaneOpen::from_frame(f) {
        Ok(o) => o,
        Err(e) => return send(s, &error_frame(code::BAD_REQUEST, &format!("a bad pane request: {e}"))),
    };
    if panes.len() >= shared.config.max_pages {
        let msg = format!("this display end has {} panes open already", panes.len());
        return send(s, &error_frame(code::TOO_MANY_PAGES, &msg));
    }
    let pane_id = shared.next_session.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let (pane, theirs) = match Pane::open(pane_id, shared, &o) {
        Ok(p) => p,
        Err(r) => {
            log(shared, id, "pane-open", &format!("error {}", r.get_num(madcawl_agent::tag::CODE).unwrap_or(0)));
            return send(s, &r);
        }
    };
    let opened = PaneOpened { session: o.session, page: pane.page, pid: pane.pid() };
    let mut out = Vec::new();
    opened.frame().encode(&mut out);
    panes.push(Held { pane, session: o.session });
    // the display end's side of the channel goes with the answer; the
    // pane keeps a copy only until the display end is heard from on it
    os::send(s, &out, &[theirs.as_fd()]).is_ok()
}
