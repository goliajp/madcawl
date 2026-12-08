//! The thread that owns an HTTP/2 connection's socket: it reads whatever
//! the server sends into the connection's state, and writes whatever the
//! requests and the state queued, sleeping in kqueue in between with no
//! timeout. It ends when the connection fails, the server closes it, or
//! the pool closed it and its last stream is done.

use super::core::{Core, code};
use super::{Conn, Shared, State};
use crate::error::NetError;
use crate::sock::Bounds;
use crate::stream::Stream;
use grpcx_io::{Events, Interest, Poll, SourceFd, Token, Waker};
use std::collections::{HashMap, VecDeque};
use std::io::ErrorKind;
use std::os::fd::AsRawFd;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SOCKET: Token = Token(0);
const WAKE: Token = Token(1);
/// request body bytes queued for the socket at a time
const BODY_BUDGET: usize = 64 << 10;
/// frames waiting for a server that does not read; past it the
/// connection ends
const MAX_UNSENT: usize = 1 << 20;

fn os(e: grpcx_io::IoError) -> NetError {
    NetError::Io(format!("kqueue: {e:?}"))
}

pub(super) fn start(mut stream: Stream) -> Result<Conn, NetError> {
    stream.set_bounds(Bounds::idle(Duration::from_secs(30)));
    stream.tcp().set_nonblocking(true)?;
    let poll = Poll::new().map_err(os)?;
    let mut fd = SourceFd::new(stream.tcp().as_raw_fd());
    poll.registry().register(&mut fd, SOCKET, Interest::READABLE.add(Interest::WRITABLE)).map_err(os)?;
    let waker = Waker::new(poll.registry(), WAKE).map_err(os)?;
    let state = State {
        core: Core::new(),
        turns: HashMap::new(),
        queue: VecDeque::new(),
        closing: false,
        gone: false,
        idle_since: Some(Instant::now()),
        last_heard: Instant::now(),
    };
    let shared = Arc::new(Shared { state: Mutex::new(state), waker });
    let s = shared.clone();
    std::thread::Builder::new()
        .name("netd-h2".into())
        .spawn(move || run(&s, stream, poll))
        .map_err(|e| NetError::Io(format!("http/2 thread: {e}")))?;
    Ok(Conn { shared })
}

fn run(shared: &Shared, mut stream: Stream, mut poll: Poll) {
    let mut events = Events::with_capacity(4);
    let mut rbuf = vec![0u8; 32 << 10];
    let mut wbuf: Vec<u8> = Vec::new();
    let mut lost: Option<NetError> = None;
    loop {
        let mut eof = false;
        while lost.is_none() && !eof {
            match stream.read_nb(&mut rbuf) {
                Ok(0) => eof = true,
                Ok(n) => {
                    let mut s = shared.lock();
                    s.core.feed(&rbuf[..n]);
                    s.last_heard = Instant::now();
                    s.notify();
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => lost = Some(e.into()),
            }
        }
        let done = {
            let mut s = shared.lock();
            if wbuf.len() < BODY_BUDGET {
                s.core.fill(BODY_BUDGET - wbuf.len());
            }
            if wbuf.len() + s.core.out.len() > MAX_UNSENT {
                s.core.fail(code::ENHANCE_YOUR_CALM, NetError::Http("http/2: the server does not read".into()));
                s.notify();
            }
            let idle = s.core.is_idle();
            if idle && s.closing {
                s.core.fail(code::NO_ERROR, NetError::Http("http/2: connection closed".into()));
            }
            wbuf.append(&mut s.core.out);
            eof || lost.is_some() || s.core.error.is_some() || (idle && s.core.goaway.is_some())
        };
        if let Err(e) = write(&mut stream, &mut wbuf) {
            lost.get_or_insert(e);
        }
        if done || lost.is_some() {
            break;
        }
        if let Err(e) = poll.poll(&mut events, None)
            && e.kind() != grpcx_io::IoErrorKind::Interrupted
        {
            lost = Some(os(e));
            break;
        }
    }
    let mut s = shared.lock();
    if s.core.error.is_none() {
        let why = lost.unwrap_or_else(|| NetError::Http("http/2: connection closed".into()));
        if !s.core.is_idle() {
            s.core.error = Some(why);
            let open: Vec<u32> = s.core.streams.keys().copied().collect();
            s.core.touched.extend(open);
        }
    }
    s.gone = true;
    s.notify();
    drop(s);
    stream.close();
}

/// Writes what the socket takes now.
fn write(stream: &mut Stream, wbuf: &mut Vec<u8>) -> Result<(), NetError> {
    let mut at = 0;
    while at < wbuf.len() {
        match stream.write_nb(&wbuf[at..]) {
            Ok(0) => break,
            Ok(n) => at += n,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e.into()),
        }
    }
    wbuf.drain(..at);
    stream.flush_nb()?;
    Ok(())
}
