//! A connection to an origin: plain TCP or TLS over it.

use crate::sock::{Bounds, Tcp};
use crate::tls::TlsStream;
use std::io::{self, Read, Write};
use std::net::TcpStream;

pub enum Stream {
    Plain(Tcp),
    Tls(Box<TlsStream>),
}

impl Stream {
    pub fn tcp(&self) -> &TcpStream {
        match self {
            Stream::Plain(s) => s.sock(),
            Stream::Tls(t) => t.tcp(),
        }
    }

    /// What bounds every read and write from now on, the TLS layer's own
    /// included.
    pub fn set_bounds(&mut self, bounds: Bounds) {
        match self {
            Stream::Plain(s) => s.set_bounds(bounds),
            Stream::Tls(t) => t.set_bounds(bounds),
        }
    }

    /// Whether the peer closed or sent bytes while the connection sat idle;
    /// either way it cannot carry a new request.
    pub fn is_stale(&self) -> bool {
        let tcp = self.tcp();
        if tcp.set_nonblocking(true).is_err() {
            return true;
        }
        let mut b = [0u8; 1];
        let stale = !matches!(tcp.peek(&mut b), Err(ref e) if e.kind() == io::ErrorKind::WouldBlock);
        tcp.set_nonblocking(false).is_err() || stale
    }

    /// The protocol ALPN settled on; `None` for plain TCP and for a server
    /// that picked none.
    pub fn alpn(&self) -> Option<&[u8]> {
        match self {
            Stream::Plain(_) => None,
            Stream::Tls(t) => t.alpn(),
        }
    }

    /// A read on the socket in non-blocking mode (`TlsStream::read_nb`).
    pub fn read_nb(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(s) => s.sock().read(buf),
            Stream::Tls(t) => t.read_nb(buf),
        }
    }

    /// A write on the socket in non-blocking mode; 0 when nothing fits
    /// yet.
    pub fn write_nb(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(s) => match s.sock().write(buf) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(0),
                r => r,
            },
            Stream::Tls(t) => match t.write_nb(buf) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(0),
                r => r,
            },
        }
    }

    /// Sends what the TLS layer still holds; true once nothing is left.
    pub fn flush_nb(&mut self) -> io::Result<bool> {
        match self {
            Stream::Plain(_) => Ok(true),
            Stream::Tls(t) => t.flush_nb(),
        }
    }

    pub fn close(&mut self) {
        if let Stream::Tls(t) = self {
            t.close();
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(s) => s.read(buf),
            Stream::Tls(t) => t.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(s) => s.write(buf),
            Stream::Tls(t) => t.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Stream::Plain(s) => s.flush(),
            Stream::Tls(t) => t.flush(),
        }
    }
}
