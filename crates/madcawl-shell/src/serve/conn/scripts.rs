//! Between requests the session's thread also waits on what its pages'
//! running scripts wait on (`live.rs`): their network connections while
//! their requests are in flight, and their next timers. When one of
//! those comes first, the pages' scripts get a turn, under the
//! watchdog and followed by a look at the memory cap as a request is,
//! and the thread waits again. A content process reads its
//! requests through its link to the host, whose questions' waits may
//! have read them first. A session serving a display channel waits on
//! them the same way (`display.rs`).

use std::os::fd::{AsRawFd as _, RawFd};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use super::super::activation::readable_any;
use super::super::wire::{Got, read_frame};
use super::Conn;

impl Conn<'_> {
    /// The next request, or what ended the wait for one: the session
    /// idle past its pages' idle time, or its socket closed.
    pub(super) fn next_request(&mut self, s: &mut UnixStream, max: usize) -> Got {
        let mut fds = Vec::new();
        let mut ready = Vec::new();
        loop {
            let expiry = self.next_expiry();
            let expires = expiry.map(|d| Instant::now() + d);
            fds.clear();
            fds.push(s.as_raw_fd());
            let due = self.script_waits(&mut fds);
            let held = self.shared.link.as_ref().is_some_and(|l| l.has_request());
            if held || fds.len() == 1 && due.is_none() {
                return self.read_request(s, max, expiry);
            }
            if readable_any(&fds, &mut ready, sooner(expiry, due)).is_err() {
                return Got::Closed;
            }
            if ready[0] {
                return self.read_request(s, max, expiry);
            }
            self.run_scripts();
            if expires.is_some_and(|t| Instant::now() >= t) {
                return Got::Idle;
            }
        }
    }

    fn read_request(&self, s: &mut UnixStream, max: usize, wait: Option<Duration>) -> Got {
        match &self.shared.link {
            Some(link) => link.next_request(max, wait),
            None => read_frame(s, max, wait),
        }
    }

    /// Adds the descriptors the pages' running scripts wait on to `fds`;
    /// how long until one has work of its own, `None` for never.
    pub(super) fn script_waits(&self, fds: &mut Vec<RawFd>) -> Option<Duration> {
        let mut due = None;
        for (d, fd) in self.pages.iter().filter_map(|p| p.script_wake()) {
            due = sooner(due, d);
            fds.extend(fd);
        }
        due
    }

    /// A turn of the pages' scripts while a display channel is served:
    /// the pane is owed a drawing once they changed its document.
    pub(super) fn run_scripts_shown(&mut self) {
        self.run_scripts();
        if self.pages.first().is_some_and(|p| p.doc.is_stale()) {
            self.display_owed();
        }
    }

    /// A turn of each page's running script: what is due and what has
    /// arrived.
    fn run_scripts(&mut self) {
        if let Some(w) = &self.watch {
            w.begin("scripts");
        }
        let env = super::act::env(self.shared, self.id);
        for p in &mut self.pages {
            p.run_scripts(&env);
        }
        if let Some(w) = &self.watch {
            w.end();
        }
        if let Some(cap) = self.shared.config.memory_cap {
            super::super::memory::check(super::super::memory::Cap::new(cap), self.id);
        }
    }
}

/// The shorter of two waits, `None` being forever.
pub(super) fn sooner(a: Option<Duration>, b: Option<Duration>) -> Option<Duration> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}
