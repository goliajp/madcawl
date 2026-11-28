//! The channel between a host and one of its content processes: the
//! agent session's frames, forwarded as they come, and frames of the
//! host's own (`internal`) that no agent may send. While it answers a
//! request, a content process asks its host for what only the host has:
//! a page number, or a registration with the network service, which the
//! host makes in the session's own cookie partition; a page's script
//! running between requests may ask for a registration too, so a request
//! of the agent's may arrive while it waits for the answer. One buffered
//! reader serves both: a question's wait keeps the frames that are not
//! its answer for the session to read next. Its audit lines go to the
//! host too, which writes them under the session's number.

use std::collections::VecDeque;
use std::io::{self, Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use madcawl_agent::{Frame, FrameError, MAX_FRAME, kind, tag};

use super::wire::{BODY_WAIT, Got};

/// The kinds only a host and its content process exchange.
pub mod internal {
    /// Host to content: open page `PAGE` at `URL` again, `WIDTH` by
    /// `HEIGHT`, scrolled to `OFFSET`
    pub const RESTORE: u16 = 240;
    /// Host to content: the pages it holds, a line each
    pub const STATE: u16 = 241;
    /// Content to host: register a page's connection with the network
    /// service; the host names the session's partition and answers the
    /// token in `DATA`. An optional `TIMEOUT` is how many milliseconds
    /// the content process waits; the host gives up when they are spent
    pub const NET_REGISTER: u16 = 242;
    /// Content to host: a number for a page it is opening, or an error
    /// when the host holds as many pages as it may
    pub const NEW_PAGE: u16 = 243;
    /// Host to content: the agent's session has ended; close its pages
    /// and exit
    pub const END: u16 = 244;
    /// Content to host: drop the registration whose token is in `DATA`,
    /// one the host made for this session; `TIMEOUT` as for
    /// `NET_REGISTER`
    pub const NET_RELEASE: u16 = 245;
    /// Content to host, unanswered: an audit line, its fields (origin,
    /// action, role, name, result) as five `FIELD`s
    pub const AUDIT: u16 = 246;

    /// The tag the host sets on a request naming a page another session
    /// holds, which the content process then refuses as such; the host
    /// strips it from what agents send
    pub const FOREIGN: u8 = 250;

    /// Whether an agent may send `kind`.
    pub fn is_internal(kind: u16) -> bool {
        kind >= 240
    }
}

/// How long a content process waits for its host's answer.
const ASK_WAIT: Duration = Duration::from_secs(30);
/// The most frames a question's wait keeps for the session; the host
/// sends the next request only once the last is answered.
const MAX_HELD: usize = 16;

/// The next whole frame on `s`, kept in `buf` across reads that time
/// out; `None` once `deadline` passes without one.
pub fn read_until(s: &mut UnixStream, buf: &mut Vec<u8>, deadline: Instant) -> io::Result<Option<Frame>> {
    loop {
        match Frame::decode(buf) {
            Ok((f, used)) => {
                buf.drain(..used);
                return Ok(Some(f));
            }
            Err(FrameError::Short) => {}
            Err(e) => return Err(io::Error::other(format!("a bad frame: {e:?}"))),
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || !fill(s, buf, Some(left))? {
            return Ok(None);
        }
    }
}

/// Reads what `s` has into `buf`, waiting at most `wait` (forever when
/// `None`); whether anything came.
fn fill(s: &mut UnixStream, buf: &mut Vec<u8>, wait: Option<Duration>) -> io::Result<bool> {
    match s.set_read_timeout(wait.map(|w| w.max(Duration::from_millis(1)))) {
        // macos rejects it once the peer has closed; read without waiting
        Err(e) if e.kind() == io::ErrorKind::InvalidInput => s.set_nonblocking(true)?,
        r => r?,
    }
    let mut chunk = [0u8; 64 << 10];
    loop {
        return match s.read(&mut chunk) {
            Ok(0) => Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) if buf.len() + n > MAX_FRAME + 4 => Err(io::Error::other("a frame too long")),
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                Ok(true)
            }
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => Ok(false),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => Err(e),
        };
    }
}

pub fn write(s: &mut UnixStream, f: &Frame) -> io::Result<()> {
    let mut out = Vec::new();
    f.encode(&mut out);
    s.write_all(&out)
}

/// A content process's end: questions to the host, which it answers
/// while it answers a request and, registrations only, between them,
/// and the session's requests, read through the same buffer.
pub struct Link(Mutex<Inbox>);

struct Inbox {
    s: UnixStream,
    buf: Vec<u8>,
    /// frames that came while a question waited for its answer
    held: VecDeque<Frame>,
}

impl Link {
    pub fn new(s: UnixStream) -> Link {
        Link(Mutex::new(Inbox { s, buf: Vec::new(), held: VecDeque::new() }))
    }

    fn inbox(&self) -> MutexGuard<'_, Inbox> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Asks the host `f`; its answer, a RESULT or an ERROR. Any other
    /// frame before it is the session's, held for `next_request`.
    pub fn ask(&self, f: &Frame) -> io::Result<Frame> {
        let mut g = self.inbox();
        let Inbox { s, buf, held } = &mut *g;
        write(s, f)?;
        let deadline = Instant::now() + ASK_WAIT;
        let answer = loop {
            match read_until(s, buf, deadline)? {
                Some(r) if matches!(r.kind, kind::RESULT | kind::ERROR) => break Ok(r),
                Some(_) if held.len() == MAX_HELD => break Err(io::Error::other("the host sent more than a session's requests")),
                Some(other) => held.push_back(other),
                None => break Err(io::Error::new(io::ErrorKind::TimedOut, "the host did not answer in time")),
            }
        };
        let _ = s.set_read_timeout(None);
        answer
    }

    /// Whether a request, or the start of one, was read already.
    pub(crate) fn has_request(&self) -> bool {
        let g = self.inbox();
        !g.held.is_empty() || !g.buf.is_empty()
    }

    /// The session's next request, waiting at most `wait` for its first
    /// byte (forever when `None`) and `BODY_WAIT` for the rest; one longer
    /// than `max` is not read.
    pub(crate) fn next_request(&self, max: usize, wait: Option<Duration>) -> Got {
        let mut g = self.inbox();
        if let Some(f) = g.held.pop_front() {
            return Got::Frame(f);
        }
        let Inbox { s, buf, .. } = &mut *g;
        let mut body_by = None;
        loop {
            if let Some(head) = buf.first_chunk::<4>() {
                let len = u32::from_le_bytes(*head) as usize;
                if len > max {
                    return Got::TooLong(len);
                }
            }
            match Frame::decode(buf) {
                Ok((f, used)) => {
                    buf.drain(..used);
                    return Got::Frame(f);
                }
                Err(FrameError::Short) => {}
                Err(_) => return Got::Bad,
            }
            let left = match body_by {
                None if buf.is_empty() => wait,
                None => Some(*body_by.insert(Instant::now() + BODY_WAIT) - Instant::now()),
                Some(by) => Some(by.saturating_duration_since(Instant::now())),
            };
            match fill(s, buf, left) {
                Ok(true) => {}
                Ok(false) if buf.is_empty() => return Got::Idle,
                Ok(false) | Err(_) => return Got::Closed,
            }
        }
    }

    /// The number of a new page, which the host counts against its own
    /// limit; the host's error text when it may not open.
    pub fn new_page(&self) -> io::Result<Result<u32, String>> {
        let r = self.ask(&Frame::new(internal::NEW_PAGE))?;
        Ok(match r.get_num(tag::PAGE) {
            Some(p) => Ok(p as u32),
            None => Err(r.get_str(tag::TEXT).unwrap_or("no page number").to_owned()),
        })
    }

    /// A registration with the network service in the session's cookie
    /// partition, made by the host, which gives up at `by`; its token.
    pub fn net_register(&self, by: Option<Instant>) -> io::Result<Vec<u8>> {
        let r = self.ask(&with_deadline(Frame::new(internal::NET_REGISTER), by))?;
        r.field(tag::DATA).map(<[u8]>::to_vec).ok_or_else(|| io::Error::other(r.get_str(tag::TEXT).unwrap_or("no answer").to_owned()))
    }

    /// Drops a registration `net_register` made; the host gives up at
    /// `by`.
    pub fn net_release(&self, token: &[u8], by: Option<Instant>) -> io::Result<()> {
        let r = self.ask(&with_deadline(Frame::new(internal::NET_RELEASE).bytes(tag::DATA, token), by))?;
        match r.kind {
            madcawl_agent::kind::RESULT => Ok(()),
            _ => Err(io::Error::other(r.get_str(tag::TEXT).unwrap_or("not released").to_owned())),
        }
    }

    /// Sends an audit line to the host, which answers nothing.
    pub fn audit(&self, fields: [&str; 5]) -> io::Result<()> {
        let f = fields.iter().fold(Frame::new(internal::AUDIT), |f, v| f.str(tag::FIELD, v));
        write(&mut self.inbox().s, &f)
    }
}

/// `f` with the milliseconds left until `by`, when there is one.
fn with_deadline(f: Frame, by: Option<Instant>) -> Frame {
    match by {
        Some(by) => f.num(tag::TIMEOUT, by.saturating_duration_since(Instant::now()).as_millis() as u64),
        None => f,
    }
}

/// The host's deadline for question `q`: the `TIMEOUT` it carries from
/// now, or none.
pub fn deadline_of(q: &Frame) -> Option<Instant> {
    q.get_num(tag::TIMEOUT).and_then(|ms| Instant::now().checked_add(Duration::from_millis(ms)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_answered_and_a_frame_split_across_reads_is_whole() {
        let (a, mut b) = UnixStream::pair().unwrap();
        let link = Link::new(a);
        let t = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let q = read_until(&mut b, &mut buf, Instant::now() + Duration::from_secs(5)).unwrap().unwrap();
            assert_eq!(q.kind, internal::NEW_PAGE);
            let mut out = Vec::new();
            Frame::new(20).num(tag::PAGE, 7).encode(&mut out);
            b.write_all(&out[..3]).unwrap();
            std::thread::sleep(Duration::from_millis(20));
            b.write_all(&out[3..]).unwrap();
        });
        assert_eq!(link.new_page().unwrap(), Ok(7));
        t.join().unwrap();
        assert!(internal::is_internal(internal::RESTORE) && !internal::is_internal(madcawl_agent::kind::STATS));
    }

    /// A host that forwards the agent's request while the content
    /// process's registration waits for its answer: the answer is the
    /// registration's, and the request, and the one after it that came
    /// in the same read, are the session's next.
    #[test]
    fn a_request_that_comes_while_a_question_waits_is_read_next() {
        let (a, mut host) = UnixStream::pair().unwrap();
        let link = Link::new(a);
        let t = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let q = read_until(&mut host, &mut buf, Instant::now() + Duration::from_secs(5)).unwrap().unwrap();
            assert_eq!(q.kind, internal::NET_REGISTER);
            let mut out = Vec::new();
            Frame::new(kind::READ).num(tag::PAGE, 1).encode(&mut out);
            Frame::new(kind::RESULT).bytes(tag::DATA, b"token").encode(&mut out);
            Frame::new(kind::PAGES).encode(&mut out);
            host.write_all(&out).unwrap();
            host
        });
        assert_eq!(link.net_register(None).unwrap(), b"token");
        let _host = t.join().unwrap();
        assert!(link.has_request());
        let next = |l: &Link| match l.next_request(1 << 20, Some(Duration::from_millis(50))) {
            Got::Frame(f) => Some(f.kind),
            Got::Idle => None,
            _ => panic!("the stream broke"),
        };
        assert_eq!([next(&link), next(&link), next(&link)], [Some(kind::READ), Some(kind::PAGES), None]);
        assert!(!link.has_request());
    }

    #[test]
    fn a_request_longer_than_the_limit_is_not_read() {
        let (a, mut host) = UnixStream::pair().unwrap();
        let link = Link::new(a);
        let mut out = Vec::new();
        Frame::new(kind::READ).str(tag::TEXT, &"x".repeat(100)).encode(&mut out);
        host.write_all(&out).unwrap();
        assert!(matches!(link.next_request(50, None), Got::TooLong(n) if n > 50));
    }
}
