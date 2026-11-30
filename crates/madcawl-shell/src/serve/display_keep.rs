//! Panes kept after their display end hung up: the thread that served
//! it waits up to `KEEP_FOR` for a display end to claim one, ending the
//! panes whose content process ends meanwhile. A new connection that
//! claims a kept pane is handed to that thread, which answers the claim
//! and serves the connection from then on, so a pane's content process
//! and page stay where they are across the display end's restart.
//!
//! At most one thread a host keeps a display end's panes, as many as
//! the display ends that hung up holding some; each still counts as an
//! open session, so the host does not leave while panes are kept.

use std::io::Write as _;
use std::os::fd::AsRawFd as _;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use madcawl_agent::Frame;
use madcawl_wire::host::KEEP_FOR;

use super::{Held, log};
use crate::serve::{Shared, activation};

/// A connection claiming a kept pane: the stream, the version it agreed
/// and the claim.
struct Handoff {
    s: UnixStream,
    v: u32,
    claim: Frame,
}

type Slot = Arc<Mutex<Option<Handoff>>>;

struct Kept {
    /// The host's shared state, by address: a process may run more than
    /// one host in tests
    host: usize,
    pages: Vec<u32>,
    slot: Slot,
    wake: UnixStream,
}

static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

fn kept() -> std::sync::MutexGuard<'static, Vec<Kept>> {
    KEPT.lock().unwrap_or_else(|e| e.into_inner())
}

fn host_of(shared: &Shared) -> usize {
    shared as *const Shared as usize
}

/// Hands `s`, whose display end claims `page`, to the thread keeping
/// it; the stream and the claim back when no thread keeps it.
pub(super) fn hand_over(shared: &Shared, page: u32, s: UnixStream, v: u32, claim: Frame) -> Result<(), (UnixStream, Frame)> {
    let host = host_of(shared);
    let mut k = kept();
    let Some(i) = k.iter().position(|k| k.host == host && k.pages.contains(&page)) else { return Err((s, claim)) };
    let k = k.remove(i);
    *k.slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(Handoff { s, v, claim });
    let _ = (&k.wake).write_all(&[1]);
    Ok(())
}

/// Keeps `panes` for a claim: the connection that claimed one, the
/// version it agreed and its claim, or `None` once `KEEP_FOR` passed or
/// every pane's content process ended.
pub(super) fn keep(id: u32, shared: &Shared, panes: &mut Vec<Held>) -> Option<(UnixStream, u32, Option<Frame>)> {
    let (wake, waker) = UnixStream::pair().ok()?;
    let slot = Slot::default();
    let pages = panes.iter().map(|h| h.pane.page).collect();
    kept().push(Kept { host: host_of(shared), pages, slot: slot.clone(), wake: waker });
    log(shared, id, "display-keep", &format!("{} panes", panes.len()));
    let until = Instant::now() + KEEP_FOR;
    let (mut fds, mut ready) = (Vec::new(), Vec::new());
    while !panes.is_empty() {
        let left = until.saturating_duration_since(Instant::now());
        fds.clear();
        fds.push(wake.as_raw_fd());
        fds.extend(panes.iter().map(|h| h.pane.fd().unwrap_or(-1)));
        if left.is_zero() || activation::readable_any(&fds, &mut ready, Some(left)).is_err() || ready[0] {
            break;
        }
        for i in (0..panes.len()).rev() {
            if ready[i + 1] && panes[i].pane.spoke().is_some() {
                panes.remove(i).pane.end();
            }
        }
    }
    // a claim handed over before this is taken below; none comes after
    kept().retain(|k| !Arc::ptr_eq(&k.slot, &slot));
    let h = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
    match h {
        Some(h) => {
            log(shared, id, "display-claimed", "ok");
            Some((h.s, h.v, Some(h.claim)))
        }
        None => {
            log(shared, id, "display-keep-ended", &format!("{} panes", panes.len()));
            None
        }
    }
}
