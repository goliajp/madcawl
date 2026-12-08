//! One request and its response over a pooled or new connection: the
//! origin's HTTP/2 connection when it has one, else HTTP/1.1.

use super::Client;
use crate::connect::connect;
use crate::error::NetError;
use crate::h2;
use crate::http1::{self, BodySink, RawResponse, ReadLimits};
use crate::pool::{Checkout, Key, Route, Slot};
use crate::sock::{Attached, Bounds, Cancel, Tcp};
use crate::stream::Stream;
use crate::tls::TlsStream;
use alt_url::Url;
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Headers this stack adds to the requester's, the body, and when the
/// whole request has to be done.
pub struct Extra<'a> {
    pub cookie: Option<&'a str>,
    pub origin: Option<&'a str>,
    pub body: Option<&'a [u8]>,
    /// the `priority` header, sent only over HTTP/2
    pub priority: Option<&'a str>,
    pub deadline: Instant,
    pub cancel: Option<&'a Arc<Cancel>>,
}

/// New connections one request may open and find HTTP/2: one, and one
/// more after the server sent it away unprocessed. A server that closes
/// each new connection before taking a request ends the request here, not
/// at its deadline.
const MAX_NEW_H2: u32 = 2;

/// `limit`, or less when the deadline is nearer; an error once it passed.
fn within(limit: Duration, deadline: Instant) -> Result<Duration, NetError> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(NetError::Deadline);
    }
    Ok(limit.min(left))
}

fn attach<'c>(cancel: Option<&'c Arc<Cancel>>, tcp: &TcpStream) -> Result<Option<Attached<'c>>, NetError> {
    cancel.map(|c| c.attach(tcp)).transpose()
}

fn target(url: &Url) -> String {
    let path = if url.path().is_empty() { "/" } else { url.path() };
    match url.query() {
        Some(q) => format!("{path}?{q}"),
        None => path.to_owned(),
    }
}

fn host_header(url: &Url) -> String {
    let host = url.host_str().unwrap_or("");
    match url.port() {
        Some(p) => format!("{host}:{p}"),
        None => host.to_owned(),
    }
}

impl Client {
    fn open(&self, key: &Key, bounds: &Bounds) -> Result<Stream, NetError> {
        let deadline = bounds.deadline.unwrap_or_else(|| Instant::now() + self.config.request_timeout);
        let addrs = self.dns.lookup(&key.host, within(self.config.dns_timeout, deadline)?)?;
        let tcp = connect(&addrs, key.port, within(self.config.connect_timeout, deadline)?)?;
        let _attached = attach(bounds.cancel.as_ref(), &tcp)?;
        let tcp = Tcp::new(tcp, bounds.clone());
        if !key.tls {
            return Ok(Stream::Plain(tcp));
        }
        Ok(Stream::Tls(Box::new(TlsStream::handshake(tcp, &key.host, self.trust.clone())?)))
    }

    pub(super) fn exchange(
        &self,
        method: &str,
        url: &Url,
        headers: &[(String, Vec<u8>)],
        extra: Extra<'_>,
        sink: &mut dyn BodySink,
    ) -> Result<RawResponse, NetError> {
        let key = Key {
            tls: url.scheme() == "https",
            host: url.host_str().ok_or_else(|| NetError::BadUrl(format!("{url}: no host")))?.to_owned(),
            port: url.port_or_known_default().ok_or_else(|| NetError::BadUrl(format!("{url}: no port")))?,
        };
        let host = host_header(url);
        let mut fields: Vec<(&str, &[u8])> = vec![
            ("Host", host.as_bytes()),
            ("User-Agent", self.config.user_agent.as_bytes()),
            ("Accept-Encoding", b"gzip, deflate, br"),
        ];
        if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("accept")) {
            fields.push(("Accept", b"*/*"));
        }
        fields.extend(headers.iter().map(|(n, v)| (n.as_str(), v.as_slice())));
        if let Some(c) = extra.cookie {
            fields.push(("Cookie", c.as_bytes()));
        }
        if let Some(o) = extra.origin {
            fields.push(("Origin", o.as_bytes()));
        }
        let target = target(url);
        let bounds = Bounds { io: self.config.io_timeout, deadline: Some(extra.deadline), cancel: extra.cancel.cloned() };
        let one = One { method, target: &target, fields: &fields, extra: &extra, bounds: &bounds };
        let cancel = extra.cancel.map(Arc::as_ref);
        let (mut retried, mut new_h2) = (false, 0);
        loop {
            let (slot, stream, reused) = match self.pool.route(&key, extra.deadline, cancel)? {
                Route::H2(conn) => match self.h2(&conn, &one, sink) {
                    Ok(raw) => return Ok(raw),
                    Err(f) if f.retry && !retried => {
                        retried = true;
                        continue;
                    }
                    Err(f) => return Err(f.error),
                },
                Route::Open(opening) => {
                    if new_h2 >= MAX_NEW_H2 {
                        return Err(NetError::Http(format!("http/2: the server closed {new_h2} new connections before taking the request")));
                    }
                    let started = self.open(&key, &bounds).and_then(|stream| match stream.alpn() {
                        Some(b"h2") => h2::Conn::start(stream).map(Err),
                        _ => Ok(Ok(stream)),
                    });
                    let stream = match started {
                        Ok(Ok(stream)) => stream,
                        Ok(Err(conn)) => {
                            self.pool.adopt(&key, conn);
                            new_h2 += 1;
                            continue;
                        }
                        Err(e) => {
                            opening.failed();
                            return Err(e);
                        }
                    };
                    // the slot first: a request let through by learning the origin
                    // speaks http/1.1 must not queue ahead of the one already holding a
                    // counted connection
                    let Checkout::Slot(slot, _) = self.pool.checkout(&key, extra.deadline, cancel, true)? else {
                        unreachable!("a checkout with a stream takes a slot")
                    };
                    self.pool.learn(&key, false);
                    drop(opening);
                    (slot, stream, false)
                }
                Route::H1 => match self.pool.checkout(&key, extra.deadline, cancel, false)? {
                    Checkout::H2 => continue,
                    Checkout::Slot(slot, Some(idle)) => (slot, idle, true),
                    Checkout::Slot(slot, None) => (slot, self.open(&key, &bounds)?, false),
                },
            };
            if let Some(raw) = self.h1(&key, slot, stream, reused, &one, sink)? {
                return Ok(raw);
            }
            new_h2 += 1;
        }
    }

    /// HTTP/1.1 over `stream`; `None` when `stream` is new and its server
    /// chose HTTP/2, which leaves the stream to the pool as the origin's
    /// HTTP/2 connection.
    fn h1(
        &self,
        key: &Key,
        slot: Slot<'_>,
        mut stream: Stream,
        mut reused: bool,
        one: &One<'_>,
        sink: &mut dyn BodySink,
    ) -> Result<Option<RawResponse>, NetError> {
        if stream.alpn() == Some(b"h2") {
            drop(slot);
            self.pool.adopt(key, h2::Conn::start(stream)?);
            return Ok(None);
        }
        let limits = ReadLimits { max_body: self.config.max_body };
        loop {
            stream.set_bounds(one.bounds.clone());
            let attached = attach(one.extra.cancel, stream.tcp())?;
            let sent = http1::write_request(&mut stream, one.method, one.target, one.fields, one.extra.body);
            let result = match sent {
                Ok(()) => http1::read_response(&mut stream, one.method, &limits, sink),
                Err(error) => Err(http1::ExchangeError { error, nothing_received: true }),
            };
            drop(attached);
            match result {
                Ok(raw) => {
                    stream.set_bounds(Bounds::idle(self.config.io_timeout));
                    if raw.reusable {
                        self.pool.checkin(slot, stream);
                    } else {
                        stream.close();
                    }
                    return Ok(Some(raw));
                }
                Err(e) if reused && e.nothing_received && !matches!(e.error, NetError::Deadline | NetError::Cancelled) => {
                    stream = self.open(key, one.bounds)?;
                    reused = false;
                    if stream.alpn() == Some(b"h2") {
                        drop(slot);
                        self.pool.adopt(key, h2::Conn::start(stream)?);
                        return Ok(None);
                    }
                }
                Err(e) => return Err(e.error),
            }
        }
    }

    fn h2(&self, conn: &h2::Conn, one: &One<'_>, sink: &mut dyn BodySink) -> Result<RawResponse, h2::Failure> {
        let authority = one.fields.iter().find(|(n, _)| *n == "Host").map_or(&b""[..], |(_, v)| v);
        let mut fields: Vec<(String, Vec<u8>)> = vec![
            (":method".into(), one.method.as_bytes().to_vec()),
            (":scheme".into(), b"https".to_vec()),
            (":authority".into(), authority.to_vec()),
            (":path".into(), one.target.as_bytes().to_vec()),
        ];
        for (n, v) in one.fields.iter().filter(|(n, _)| *n != "Host") {
            let name = n.to_ascii_lowercase();
            if !matches!(name.as_str(), "connection" | "keep-alive" | "proxy-connection" | "transfer-encoding" | "upgrade" | "te") {
                fields.push((name, v.to_vec()));
            }
        }
        if let Some(p) = one.extra.priority
            && !fields.iter().any(|(n, _)| n == "priority")
        {
            fields.push(("priority".into(), p.as_bytes().to_vec()));
        }
        let x = h2::Exchange {
            method: one.method,
            fields,
            body: one.extra.body,
            io: self.config.io_timeout,
            deadline: one.extra.deadline,
            cancel: one.extra.cancel,
            max_body: self.config.max_body,
        };
        conn.exchange(&x, sink)
    }
}

/// One request as both protocols take it.
struct One<'a> {
    method: &'a str,
    target: &'a str,
    fields: &'a [(&'a str, &'a [u8])],
    extra: &'a Extra<'a>,
    bounds: &'a Bounds,
}
