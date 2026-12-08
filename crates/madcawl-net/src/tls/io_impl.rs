//! Plaintext reads and writes over the records: blocking (`Read`,
//! `Write`) for HTTP/1.1, and non-blocking for an HTTP/2 connection's
//! I/O thread.

use super::{TlsStream, io_tls};
use std::io::{self, Read, Write};

impl TlsStream {
    /// Plaintext into `buf` on a non-blocking socket: what the records
    /// already in hand hold, else what the socket has; `WouldBlock` when
    /// it has nothing, 0 at the end. Pending records are not flushed
    /// here (see `flush_nb`), so a full send side never stops a read.
    pub fn read_nb(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let plain = self.conn.read_plain();
            if !plain.is_empty() {
                let n = plain.len().min(buf.len());
                buf[..n].copy_from_slice(&plain[..n]);
                self.conn.read_ack(n).map_err(io_tls)?;
                return Ok(n);
            }
            if self.conn.peer_closed() {
                return Ok(0);
            }
            if let Some(e) = self.conn.error() {
                return Err(io_tls(e));
            }
            let room = self.conn.recv_buf();
            if room.is_empty() {
                return Err(io::Error::other("tls receive buffer stuck"));
            }
            let n = self.tcp.sock().read(room)?;
            if n == 0 {
                return Ok(0);
            }
            self.conn.recv_ack(n).map_err(io_tls)?;
        }
    }

    /// Writes pending records to a non-blocking socket; true once none
    /// are left, false when the socket is full.
    pub fn flush_nb(&mut self) -> io::Result<bool> {
        while !self.conn.send_buf().is_empty() {
            match self.tcp.sock().write(self.conn.send_buf()) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => self.conn.send_ack(n).map_err(io_tls)?,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(false),
                Err(e) => return Err(e),
            }
        }
        Ok(true)
    }

    /// Takes what fits of `buf` into one record and tries to send it;
    /// 0 while earlier records still wait for the socket.
    pub fn write_nb(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() || !self.flush_nb()? {
            return Ok(0);
        }
        let room = self.conn.write_plain().map_err(io_tls)?;
        let n = room.len().min(buf.len());
        room[..n].copy_from_slice(&buf[..n]);
        self.conn.encrypt_in_place(n).map_err(io_tls)?;
        self.flush_nb()?;
        Ok(n)
    }
}

impl Read for TlsStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let plain = self.conn.read_plain();
            if !plain.is_empty() {
                let n = plain.len().min(buf.len());
                buf[..n].copy_from_slice(&plain[..n]);
                self.conn.read_ack(n).map_err(io_tls)?;
                return Ok(n);
            }
            if self.conn.peer_closed() {
                return Ok(0);
            }
            if let Some(e) = self.conn.error() {
                return Err(io_tls(e));
            }
            self.flush_records()?;
            let room = self.conn.recv_buf();
            if room.is_empty() {
                return Err(io::Error::other("tls receive buffer stuck"));
            }
            let n = self.tcp.read(room)?;
            if n == 0 {
                return Ok(0);
            }
            if let Err(e) = self.conn.recv_ack(n) {
                let _ = self.flush_records();
                return Err(io_tls(e));
            }
        }
    }
}

impl Write for TlsStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        for _ in 0..2 {
            let room = self.conn.write_plain().map_err(io_tls)?;
            if !room.is_empty() {
                let n = room.len().min(buf.len());
                room[..n].copy_from_slice(&buf[..n]);
                self.conn.encrypt_in_place(n).map_err(io_tls)?;
                self.flush_records()?;
                return Ok(n);
            }
            self.flush_records()?;
        }
        Err(io::Error::other("tls send buffer has no room"))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flush_records()
    }
}
