//! What script did that the embedder is told of and the host did not
//! act on: exceptions nothing caught, console calls and navigations not
//! followed, in the order they happened, at most [`MAX_NOTES`] of them.
//! Each note has a level: console log and info below warn below error
//! below the rest. Of the console calls between two takes the first
//! `MAX_CONSOLE_NOTES` are kept; past them a call takes the place of the
//! last kept one of the lowest level below its own. Past `MAX_NOTES` the
//! oldest note of the lowest level goes, or the new one when its level
//! is lower than every other. The first console note of the highest
//! level kept is displaced only by a console call of a higher level,
//! which takes its place as the protected note, as it says most of what
//! went wrong.
//! Every call and note dropped is counted in one note at the end. Kept
//! for the embedder, which decides where they go: they may hold URLs,
//! and so what a page put in them.

use std::collections::VecDeque;
use std::fmt;

use madcawl_js::{AbortCause, Engine, Halt};

use crate::host::DomHost;
use crate::nav::Navigation;
use crate::report::ScriptError;

/// Notes a host keeps. A take may give one more, the count of the calls
/// and notes dropped.
pub const MAX_NOTES: usize = 32;
/// Script stopped in a promise job the engine ran as a call returned.
const JOB_STOPPED: &str = "script stopped: a promise job ran past the time limit; \
                           the jobs queued after it were dropped";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    Exception(ScriptError),
    Navigation(Navigation),
    /// A navigation script asked for to a URL longer than one is
    /// recorded to.
    NavigationTooLong,
    /// An iframe got no navigable: as many as a host keeps were alive.
    FrameLimit,
    /// A message posted to a window was dropped: as many wait for it as
    /// a window may have.
    MessageLimit,
    /// A `console.error`, `warn`, `info` or `log` call (`console.rs`).
    Console(crate::console::ConsoleCall),
    /// Console calls and notes not kept since the last take, as more were.
    Dropped(u32),
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Note::Exception(x) => write!(f, "uncaught exception: {x}"),
            Note::Navigation(n) => write!(f, "navigation not followed: {n}"),
            Note::NavigationTooLong => f.write_str("navigation not followed: URL over 2 MiB"),
            Note::MessageLimit => write!(f, "message to a window dropped: {} wait for it", crate::window_messages::MAX_PENDING),
            Note::FrameLimit => write!(f, "iframe left without a document: {} are alive", crate::frames::MAX_FRAMES),
            Note::Console(c) if c.stack.is_empty() => write!(f, "console.{}: {}", c.level, c.text),
            Note::Console(c) => write!(f, "console.{}: {} stack: {}", c.level, c.text, c.stack),
            Note::Dropped(n) => write!(f, "notes: {n} more dropped"),
        }
    }
}

#[derive(Default)]
pub(crate) struct Notes {
    kept: VecDeque<Note>,
    /// Console calls and notes not kept since the last take.
    dropped: u32,
}

impl<E: Engine> DomHost<E> {
    /// The notes since the last call, oldest first.
    pub fn take_notes(&mut self) -> Vec<Note> {
        // the count goes after the notes kept, one past `MAX_NOTES` when
        // they are as many, so that it displaces none of them
        if self.notes.dropped > 0 {
            let n = std::mem::take(&mut self.notes.dropped);
            self.notes.kept.push_back(Note::Dropped(n));
        }
        self.notes.kept.drain(..).collect()
    }

    /// Script the engine aborted, once no script is on the stack:
    /// reported as an exception nothing caught, and the isolate resumed,
    /// so the page's next script runs; whether it was.
    pub(crate) fn recover(&mut self, e: &mut E) -> bool {
        if e.in_script() || e.halt() != Halt::Aborted {
            return false;
        }
        let message = match e.abort_cause() {
            AbortCause::Asked => "script stopped",
            AbortCause::TimeLimit => "script stopped: it ran past the time limit",
            AbortCause::TimeLimitInJob => JOB_STOPPED,
        }
        .to_owned();
        self.note(Note::Exception(ScriptError { message, source: String::new(), line: 0, column: 0, stack: String::new() }));
        e.resume().expect("an engine that aborts resumes");
        true
    }

    /// A microtask checkpoint, recovered from an abort in it.
    pub(crate) fn checkpoint(&mut self, e: &mut E) {
        self.run_microtasks_and_records(e);
        self.recover(e);
    }

    /// Whether a console call of `level` is kept, decided before its
    /// arguments are read: one that is not is only counted, as is one
    /// `note` would drop at once. Past `MAX_CONSOLE_NOTES` a call takes
    /// the place of the last kept call of the lowest level below its own,
    /// of the protected note only when its level is higher.
    pub(crate) fn console_kept(&mut self, level: &str) -> bool {
        let kept = &mut self.notes.kept;
        let own = rank(level);
        let keep = protected(kept, Some(own));
        if kept.iter().filter(|n| matches!(n, Note::Console(_))).count() < crate::console::MAX_CONSOLE_NOTES {
            // a call `note` would drop at once is not read either
            let room = kept.len() < MAX_NOTES || kept.iter().enumerate().any(|(i, n)| Some(i) != keep && self::level(n) <= own);
            if room {
                return true;
            }
            self.notes.dropped = self.notes.dropped.saturating_add(1);
            return false;
        }
        self.notes.dropped = self.notes.dropped.saturating_add(1);
        let mut lowest: Option<(usize, u8)> = None;
        for (i, n) in kept.iter().enumerate() {
            if let Note::Console(k) = n
                && Some(i) != keep
                && rank(k.level) < own
                && lowest.is_none_or(|(_, r)| rank(k.level) <= r)
            {
                lowest = Some((i, rank(k.level)));
            }
        }
        match lowest {
            Some((i, _)) => {
                kept.remove(i);
                true
            }
            None => false,
        }
    }

    /// Keep `n`; when they are `MAX_NOTES`, the oldest note of the lowest
    /// level but the protected one goes, or `n` when its level is lower
    /// than every one of those, and the drop is counted. A console note
    /// of a higher level than the protected one may displace it.
    pub(crate) fn note(&mut self, n: Note) {
        let kept = &mut self.notes.kept;
        if kept.len() < MAX_NOTES {
            kept.push_back(n);
            return;
        }
        self.notes.dropped = self.notes.dropped.saturating_add(1);
        let by = match &n {
            Note::Console(k) => Some(rank(k.level)),
            _ => None,
        };
        let keep = protected(kept, by);
        let mut lowest: Option<(usize, u8)> = None;
        for (i, k) in kept.iter().enumerate() {
            if Some(i) != keep && lowest.is_none_or(|(_, r)| level(k) < r) {
                lowest = Some((i, level(k)));
            }
        }
        match lowest {
            Some((i, r)) if r <= level(&n) => {
                kept.remove(i);
                kept.push_back(n);
            }
            _ => {}
        }
    }
}

/// The first console note of the highest level kept, which nothing
/// displaces but a console call of a higher level, of level `by`.
fn protected(kept: &VecDeque<Note>, by: Option<u8>) -> Option<usize> {
    let mut best: Option<(usize, u8)> = None;
    for (i, n) in kept.iter().enumerate() {
        if let Note::Console(k) = n
            && best.is_none_or(|(_, r)| rank(k.level) > r)
        {
            best = Some((i, rank(k.level)));
        }
    }
    best.filter(|&(_, r)| by.is_none_or(|b| b <= r)).map(|(i, _)| i)
}

/// The level of a note: a console call's, below every other kind.
fn level(n: &Note) -> u8 {
    match n {
        Note::Console(k) => rank(k.level),
        _ => 3,
    }
}

/// How much a console call of `level` says of what went wrong.
fn rank(level: &str) -> u8 {
    match level {
        "error" => 2,
        "warn" => 1,
        _ => 0,
    }
}
