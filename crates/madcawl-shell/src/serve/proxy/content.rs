//! The host's handle on one content process: started with the channel
//! on its standard input, asked a frame at a time, and ended.

use std::ffi::OsString;
use std::io;
use std::os::fd::{AsRawFd as _, BorrowedFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};

use madcawl_agent::Frame;

use crate::serve::link::{internal, read_until, write};
use crate::serve::{code, error_frame, memory};

/// Where a content process holding a pane page finds its display
/// channel.
pub(super) const DISPLAY_FD: i32 = 3;
const F_SETFD: i32 = 2;

unsafe extern "C" {
    fn dup2(from: i32, to: i32) -> i32;
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
}

/// How long an ended session's content process may take to close its
/// pages before it is killed.
const FINISH_WAIT: Duration = Duration::from_secs(30);

/// The most frames read while idle before the host looks at the agent's
/// side again; a process that keeps talking is read on the next turn.
const IDLE_FRAMES: usize = 64;

/// The answer to a question other than a network registration asked
/// while no request is open.
pub(super) const IDLE_REFUSED: &str = "the host takes that question only while it answers a request";
/// Registrations and releases the host makes for a content process
/// between two requests: one a page's script needs for its cookies, and
/// again after the network process was restarted, but not a stream of
/// them, each a round trip on the host's control channel.
const IDLE_NET_QUESTIONS: u32 = 16;
pub(super) const IDLE_NET_SPENT: &str = "the host makes no more network registrations before the next request";

pub(super) struct Content {
    child: Child,
    s: UnixStream,
    buf: Vec<u8>,
    /// registrations and releases asked since the last request
    idle_net: u32,
}

/// Answers a content process's question; nothing for a notice.
pub(super) type Answer<'a> = &'a mut dyn FnMut(&Frame) -> Option<Frame>;

/// Why an answer did not come.
pub(super) enum Fault {
    /// The process ended; how
    Ended(String),
    /// Nothing came within the wait
    Hung,
}

/// What a content process's exit status says.
pub(super) fn describe(s: ExitStatus) -> String {
    match (s.code(), s.signal()) {
        (Some(memory::EXIT_CODE), _) => "it went over its memory cap".into(),
        (Some(c), _) => format!("it exited with status {c}"),
        (None, Some(sig)) => format!("it was ended by signal {sig}"),
        _ => format!("{s}"),
    }
}

impl Content {
    /// Starts `exe` with `args`; a `display` channel goes to it at
    /// [`DISPLAY_FD`].
    pub fn start(exe: &Path, args: &[OsString], display: Option<OwnedFd>) -> io::Result<Content> {
        let (host, theirs) = UnixStream::pair()?;
        let mut cmd = Command::new(exe);
        cmd.args(args).stdin(Stdio::from(OwnedFd::from(theirs))).stdout(Stdio::null());
        if let Some(d) = &display {
            let raw = d.as_raw_fd();
            // SAFETY: only dup2 and fcntl run between fork and exec, both
            // async-signal-safe; `display` stays open here until spawn returns
            unsafe {
                cmd.pre_exec(move || {
                    let r = match raw == DISPLAY_FD {
                        true => fcntl(raw, F_SETFD, 0),
                        false => dup2(raw, DISPLAY_FD),
                    };
                    if r < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
                });
            }
            cmd.args(["--display-fd", &DISPLAY_FD.to_string()]);
        }
        let child = cmd.spawn()?;
        drop(display);
        Ok(Content { child, s: host, buf: Vec::new(), idle_net: 0 })
    }

    /// A handle on `child`, which speaks on `s`, for tests that play the
    /// content process.
    #[cfg(test)]
    pub fn fake(child: Child, s: UnixStream) -> Content {
        Content { child, s, buf: Vec::new(), idle_net: 0 }
    }

    pub fn pid(&self) -> i32 {
        self.child.id() as i32
    }

    pub fn fd(&self) -> RawFd {
        self.s.as_raw_fd()
    }

    /// The answer to `f`. Questions the process asks meanwhile are
    /// answered with `answer`, which answers notices with nothing.
    pub fn ask(&mut self, f: &Frame, wait: Duration, answer: Answer) -> Result<Frame, Fault> {
        self.ask_with(f, None, wait, answer)
    }

    /// As [`Content::ask`], `fd` going with the frame.
    pub fn ask_with(&mut self, f: &Frame, fd: Option<BorrowedFd>, wait: Duration, answer: Answer) -> Result<Frame, Fault> {
        let deadline = Instant::now() + wait;
        self.idle_net = 0;
        let sent = match fd {
            None => write(&mut self.s, f),
            Some(fd) => {
                let mut out = Vec::new();
                f.encode(&mut out);
                madcawl_wire::os::send(&self.s, &out, &[fd])
            }
        };
        if sent.is_err() {
            return Err(Fault::Ended(self.reap()));
        }
        loop {
            match read_until(&mut self.s, &mut self.buf, deadline) {
                Ok(Some(q)) if internal::is_internal(q.kind) => {
                    if let Some(a) = answer(&q)
                        && write(&mut self.s, &a).is_err()
                    {
                        return Err(Fault::Ended(self.reap()));
                    }
                }
                Ok(Some(r)) => return Ok(r),
                Ok(None) => return Err(Fault::Hung),
                Err(_) => return Err(Fault::Ended(self.reap())),
            }
        }
    }

    /// Reads what the process said while no request was open: audit
    /// lines, and the network registrations a page's script running
    /// between requests asks for, at most `IDLE_NET_QUESTIONS` of them and
    /// their releases, to `answer`; any other question is refused, a page
    /// number waiting for a request. How it ended, when it has.
    pub fn idle_read(&mut self, answer: Answer) -> Option<String> {
        let mut deadline = Instant::now() + Duration::from_millis(50);
        for _ in 0..IDLE_FRAMES {
            match read_until(&mut self.s, &mut self.buf, deadline) {
                Ok(Some(q)) => {
                    let a = match q.kind {
                        internal::NET_REGISTER | internal::NET_RELEASE if self.idle_net == IDLE_NET_QUESTIONS => {
                            Some(error_frame(code::REFUSED, IDLE_NET_SPENT))
                        }
                        internal::NET_REGISTER | internal::NET_RELEASE => {
                            self.idle_net += 1;
                            answer(&q)
                        }
                        internal::AUDIT | internal::DISPLAY_HEARD => answer(&q),
                        k if internal::is_internal(k) => Some(error_frame(code::REFUSED, IDLE_REFUSED)),
                        _ => None,
                    };
                    if let Some(a) = a
                        && write(&mut self.s, &a).is_err()
                    {
                        return Some(self.reap());
                    }
                    deadline = Instant::now();
                }
                Ok(None) => return None,
                Err(_) => return Some(self.reap()),
            }
        }
        None
    }

    /// Whether the process ended with success, which is how a content
    /// process ends a session left idle with no pages.
    pub fn ended_well(&mut self) -> bool {
        self.child.try_wait().ok().flatten().is_some_and(|s| s.success())
    }

    /// Waits for the process to end, killing it if it has not; how it
    /// ended.
    pub fn reap(&mut self) -> String {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match self.child.try_wait() {
                Ok(Some(s)) => return describe(s),
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
                _ => return self.kill(),
            }
        }
    }

    /// Kills the process, which this host started and is its own.
    pub fn kill(&mut self) -> String {
        let _ = self.child.kill();
        self.child.wait().map_or_else(|e| e.to_string(), describe)
    }

    /// Ends the session: the process closes its pages, asking what it
    /// needs on the way, and exits.
    pub fn finish(mut self, answer: Answer) {
        if write(&mut self.s, &Frame::new(internal::END)).is_err() {
            self.reap();
            return;
        }
        let deadline = Instant::now() + FINISH_WAIT;
        loop {
            match read_until(&mut self.s, &mut self.buf, deadline) {
                Ok(Some(q)) if internal::is_internal(q.kind) => {
                    if let Some(a) = answer(&q) {
                        let _ = write(&mut self.s, &a);
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) => {
                    self.kill();
                    return;
                }
                Err(_) => {
                    self.reap();
                    return;
                }
            }
        }
    }
}

impl Drop for Content {
    fn drop(&mut self) {
        if let Ok(None) = self.child.try_wait() {
            self.kill();
        }
    }
}
