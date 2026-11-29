//! What script did that the embedder is told of and the host did not
//! act on: exceptions nothing caught, `console.error` and `console.warn`
//! calls and navigations not followed, in the order they happened, the
//! last [`MAX_NOTES`] of them. Of the console calls between two takes
//! the first `MAX_CONSOLE_NOTES` are kept, as the first says most of
//! what went wrong, an error in place of the last warning kept; the
//! rest are counted in one note at the end. Kept for the
//! embedder, which decides where they go: they may hold URLs, and so
//! what a page put in them.

use std::collections::VecDeque;
use std::fmt;

use madcawl_js::{AbortCause, Engine, Halt};

use crate::host::DomHost;
use crate::nav::Navigation;
use crate::report::ScriptError;

/// Notes a host keeps; older ones are dropped. A take may give one more,
/// the count of the console calls dropped.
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
    /// A `console.error` or `console.warn` call (`console.rs`).
    Console(crate::console::ConsoleCall),
    /// Console calls not kept since the last take, as more were.
    ConsoleDropped(u32),
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Note::Exception(x) => write!(f, "uncaught exception: {x}"),
            Note::Navigation(n) => write!(f, "navigation not followed: {n}"),
            Note::NavigationTooLong => f.write_str("navigation not followed: URL over 2 MiB"),
            Note::FrameLimit => write!(f, "iframe left without a document: {} are alive", crate::frames::MAX_FRAMES),
            Note::Console(c) if c.stack.is_empty() => write!(f, "console.{}: {}", c.level, c.text),
            Note::Console(c) => write!(f, "console.{}: {} stack: {}", c.level, c.text, c.stack),
            Note::ConsoleDropped(n) => write!(f, "console: {n} more calls dropped"),
        }
    }
}

#[derive(Default)]
pub(crate) struct Notes {
    kept: VecDeque<Note>,
    /// Console calls not kept since the last take.
    dropped: u32,
}

impl<E: Engine> DomHost<E> {
    /// The notes since the last call, oldest first.
    pub fn take_notes(&mut self) -> Vec<Note> {
        // the count goes after the notes kept, one past `MAX_NOTES` when
        // they are as many, so that it displaces none of them
        if self.notes.dropped > 0 {
            let n = std::mem::take(&mut self.notes.dropped);
            self.notes.kept.push_back(Note::ConsoleDropped(n));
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

    /// Whether a console call of `level` (`error` or `warn`) is kept, decided
    /// before its arguments are read: one that is not is only counted. A
    /// kept error may take the place of the last warning kept, never of
    /// the first console note.
    pub(crate) fn console_kept(&mut self, level: &str) -> bool {
        let kept = &mut self.notes.kept;
        if kept.iter().filter(|n| matches!(n, Note::Console(_))).count() < crate::console::MAX_CONSOLE_NOTES {
            return true;
        }
        self.notes.dropped = self.notes.dropped.saturating_add(1);
        let first = kept.iter().position(|n| matches!(n, Note::Console(_)));
        let last_warn = kept.iter().rposition(|n| matches!(n, Note::Console(k) if k.level == "warn")).filter(|&i| Some(i) != first);
        match last_warn {
            Some(i) if level == "error" => {
                kept.remove(i);
                true
            }
            _ => false,
        }
    }

    /// Keep `n`, dropping the oldest note when they are `MAX_NOTES`, but
    /// for the first console note, which says most of what went wrong.
    pub(crate) fn note(&mut self, n: Note) {
        let kept = &mut self.notes.kept;
        if kept.len() == MAX_NOTES {
            let first_is_console = matches!(kept.front(), Some(Note::Console(_)));
            kept.remove(usize::from(first_is_console));
        }
        kept.push_back(n);
    }
}
