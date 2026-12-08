//! The requests a document's script makes while it loads, an
//! XMLHttpRequest's, a fetch()'s and a worker's script, fetched on the
//! page's connection as its script sources are: in the agent session's
//! cookie partition, in the page's request log and in what a wait counts
//! as in flight. Each carries its method, headers and body, the document that
//! made it, its credentials mode and its mode, which the network service
//! applies at every hop (cookies, `Origin`, where it may go), and its
//! redirect mode, which may fail it at the first redirect; the network
//! service drops the headers a requester may not set. Its response goes
//! back whole, whatever its status, marked when it passed a CORS check. A
//! document makes at most `MAX_SCRIPT_FETCHES`, each with a body of at
//! most `MAX_BODY` bytes; past that, one fails at once.

use std::collections::HashMap;

use madcawl_net::Url;
pub use madcawl_net::fetch::{Credentials, Mode, Redirect};
use madcawl_net::fetch::Destination;
use madcawl_net::wire::{Frame, kind, tag};

use super::loader::{Loader, Pending, Stage};
use super::net::NetConn;
use super::reqlog::RequestLog;
use super::scripts::{Scripting, initiator};

/// The most requests one document's script makes.
pub const MAX_SCRIPT_FETCHES: usize = 1024;
/// The longest request body sent, in bytes: a frame carries it whole.
pub const MAX_BODY: usize = 8 << 20;
/// The initiator of a request made by a document whose origin is opaque.
pub(crate) const OPAQUE: &str = "about:blank";

/// A request a document's script made.
pub struct ScriptFetch {
    pub id: u64,
    /// `xhr` or `worker`, as the request log shows it
    pub what: &'static str,
    pub method: String,
    /// Absolute
    pub url: String,
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Option<Vec<u8>>,
    /// The URL of the document that made it; `None` for a document whose
    /// origin is opaque
    pub initiator: Option<String>,
    pub credentials: Credentials,
    pub mode: Mode,
    pub redirect: Redirect,
}

/// The response to a request a document's script made.
pub struct ScriptResponse {
    pub status: u16,
    pub status_text: String,
    /// The URL it ended at, after redirects
    pub url: String,
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Vec<u8>,
    /// It passed a CORS check: a hop went to another origin than the
    /// initiator's
    pub cors: bool,
}

/// The requests of a document's script in flight: network request id
/// to the page's request id, and how many were asked for.
#[derive(Default)]
pub(crate) struct ScriptFetches {
    pub(super) by_net: HashMap<u64, u64>,
    asked: usize,
}

impl Pending {
    /// What a request script made keeps of its response's head: the
    /// reason phrase and the headers; and any request whether its
    /// response passed the CORS check.
    pub(super) fn keep_head(&mut self, head: &Frame) {
        if matches!(self.what, "xhr" | "worker" | "fetch" | "module") {
            self.reason = head.get_str(tag::REASON).unwrap_or("").to_owned();
            self.headers = head.headers();
        }
        self.cors = head.get_num(tag::CORS) == Some(1);
    }

    /// The response of a request that did not fail, of any status.
    pub fn into_response(mut self) -> Option<ScriptResponse> {
        let status = self.status.filter(|_| self.failed.is_none())?;
        let url = self.urls.pop().unwrap_or(self.url);
        Some(ScriptResponse { status, status_text: self.reason, url, headers: self.headers, body: self.body, cors: self.cors })
    }
}

impl Loader {
    /// Drops the requests script made that ended and that no script left
    /// will take: those of a document that is gone.
    pub(crate) fn drop_script_responses(&mut self) {
        let owner = match (&self.stage, &self.live) {
            (Stage::Scripts(s), _) | (_, Some(s)) => Some(&s.requests.by_net),
            _ => None,
        };
        self.inflight.retain(|(id, p)| !(p.is_done() && matches!(p.what, "xhr" | "worker" | "fetch" | "module")) || owner.is_some_and(|o| o.contains_key(id)));
    }

    /// Drops every request the document of `s` and its script made,
    /// ended or not: that document is gone; those still in flight are
    /// logged as let go.
    pub(crate) fn drop_requests_of(&mut self, s: &Scripting, log: &mut RequestLog) {
        self.inflight.retain_mut(|(id, p)| {
            let owned = s.owns(*id);
            if owned && !p.is_done() {
                p.failed = Some("its document is gone".into());
                log.push(p.entry());
            }
            !owned
        });
    }
}

impl Scripting {
    /// Asks for the requests the page's script made since the last call,
    /// and hands it the responses that have arrived.
    pub(crate) fn script_fetches(&mut self, conn: &mut NetConn, inflight: &mut Vec<(u64, Pending)>) -> std::io::Result<()> {
        for id in self.page.aborted() {
            if let Some((&net, _)) = self.requests.by_net.iter().find(|(_, p)| **p == id) {
                conn.abort_waiting(net);
            }
        }
        for f in self.page.fetches() {
            let http = Url::parse(&f.url).is_ok_and(|u| matches!(u.scheme(), "http" | "https"));
            if !http || self.requests.asked >= MAX_SCRIPT_FETCHES || f.body.as_ref().is_some_and(|b| b.len() > MAX_BODY) {
                self.page.fetch_done(f.id, None);
                continue;
            }
            let credentials = match f.credentials {
                Credentials::Omit => 0,
                Credentials::Include => 1,
                Credentials::SameOrigin => 2,
            };
            let mode = match f.mode {
                Mode::NoCors => 0,
                Mode::Cors => 1,
                Mode::SameOrigin => 2,
            };
            let redirect = match f.redirect {
                Redirect::Follow => 0,
                Redirect::Manual => 1,
                Redirect::Error => 2,
            };
            let mut frame = Frame::new(kind::FETCH)
                .str(tag::METHOD, &f.method)
                .str(tag::URL, &f.url)
                .str(tag::INITIATOR, &f.initiator.as_deref().map_or_else(|| OPAQUE.to_owned(), initiator))
                .num(tag::CREDENTIALS, credentials)
                .num(tag::MODE, mode)
                .num(tag::REDIRECT, redirect)
                .num(tag::DESTINATION, destination(f.what).wire());
            for (n, v) in &f.headers {
                frame = frame.header(n, v);
            }
            if let Some(b) = &f.body {
                frame = frame.bytes(tag::BODY, b);
            }
            let net = conn.fetch(frame)?;
            inflight.push((net, Pending::new(f.what, &f.method, f.url)));
            self.requests.by_net.insert(net, f.id);
            self.requests.asked += 1;
        }
        let done: Vec<u64> = self.requests.by_net.keys().copied().filter(|n| inflight.iter().any(|(i, p)| i == n && p.is_done())).collect();
        for net in done {
            let id = self.requests.by_net.remove(&net).expect("a script request");
            let i = inflight.iter().position(|(x, _)| *x == net).expect("its request");
            let (_, p) = inflight.remove(i);
            self.page.fetch_done(id, p.into_response());
        }
        Ok(())
    }
}

/// The destination of a script's request of kind `what`; `fetch()` and
/// XMLHttpRequest have none.
fn destination(what: &str) -> Destination {
    match what {
        "worker" => Destination::Worker,
        "module" => Destination::Script,
        _ => Destination::Empty,
    }
}
