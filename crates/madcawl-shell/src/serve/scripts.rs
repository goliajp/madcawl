//! A document's scripts, run while it loads by an engine this host does
//! not name: the executable that picks one registers it
//! ([`set_scripts`]), and without one documents load as they always did,
//! with no script run. Script sources, and the documents of iframes of
//! the page's origin, are fetched as the page's other subresources are,
//! on the page's connection to the network service:
//! in the agent session's cookie partition, in the page's request log
//! and in what a wait counts as in flight, each read under the request
//! loop's watchdog. Once the window's `load` has fired the DOM is the
//! page's document, styled and read by the agent, and the script keeps
//! running on it (`live.rs`): the DOM goes back to the script for each
//! turn of its event loop and returns to the page after it.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use madcawl_dom::Dom;
use madcawl_html::encoding::prescan;
use madcawl_html::{Decoder, Encoding};
use madcawl_net::Url;
use madcawl_net::wire::{Frame, kind, tag};

use super::doc::Parsed;
use super::loader::{Loaded, Loader, Pending, Stage};
use super::cookies::Cookies;
use super::net::NetConn;
use super::script_fetch::{ScriptFetch, ScriptFetches, ScriptResponse};
pub use super::script_nav::ScriptNavigation;

/// The most script sources one document fetches; past it a script's
/// fetch fails at once, as an `error` event.
pub const MAX_SCRIPTS: usize = 256;
/// The most iframe documents one document fetches; past it an iframe's
/// fetch fails at once, which leaves it `about:blank`.
pub const MAX_FRAME_DOCUMENTS: usize = 256;
/// The most tasks one turn of a page's event loop runs.
const TASKS_PER_TURN: usize = 10_000;

/// A document whose scripts run as it loads.
pub trait ScriptPage {
    /// The script sources asked for since the last call: an id, and the
    /// `src` value as written.
    fn requests(&mut self) -> Vec<(u64, String)>;
    /// The source of request `id`, or `None` when the fetch failed.
    fn fetched(&mut self, id: u64, text: Option<&str>);
    /// The documents iframes' `src` asked for since the last call: an
    /// id, and the URL, absolute and of the page's origin.
    fn frame_requests(&mut self) -> Vec<(u64, String)>;
    /// Iframe document request `id` ended: the URL it ended at and its
    /// text, or `None` when the fetch failed.
    fn frame_fetched(&mut self, id: u64, response: Option<(&str, &str)>);
    /// The requests script made since the last call (`script_fetch.rs`).
    fn fetches(&mut self) -> Vec<ScriptFetch>;
    /// Request `id` ended with `response`, or `None` for a network error.
    fn fetch_done(&mut self, id: u64, response: Option<ScriptResponse>);
    /// Run the tasks that are ready, at most `max`, and none after
    /// `until` once one ran (a task script runs past it is stopped only
    /// by the time limit); whether the window's `load` has fired, and
    /// how many ran.
    fn run(&mut self, max: usize, until: Instant) -> (bool, usize);
    /// How long until there is something to run: zero with a task ready
    /// or a source to ask for, the next timer otherwise; `None` with
    /// neither.
    fn due(&self) -> Option<Duration>;
    /// What happened since the last call that the page's request log
    /// shows, such as exceptions nothing caught; a line each. The
    /// navigations script asked for are not among them.
    fn take_notes(&mut self) -> Vec<String>;
    /// The last navigation script asked for since the last call, which
    /// cancels the ones before it.
    fn take_navigation(&mut self) -> Option<ScriptNavigation>;
    /// Exchange the document script runs on with `dom`: the page takes
    /// it once the window has loaded, and gives it back for each turn of
    /// the script after that, and before the page drops the script.
    fn swap_dom(&mut self, dom: &mut Dom);
    /// A key the person pressed reached `target`: fire `keydown` and
    /// `keyup` there. The page's DOM is the script's for the call.
    fn key(&mut self, _target: madcawl_dom::NodeId) {}
    /// Close the engine's host on `dom`, the document it ran on, which
    /// stays the page's as script left it: the counts its wrappers held
    /// are given back.
    fn close(self: Box<Self>, dom: &mut Dom);
}

/// Starts a document of WTF-8 `html` at `url` with its scripts run,
/// `document.cookie` in `cookies` when the page has a network, each
/// stopped once it has run for `limit` at a stretch.
pub type Open = fn(html: &[u8], url: &str, cookies: Option<Box<dyn Cookies>>, limit: Option<Duration>) -> Box<dyn ScriptPage>;

static OPEN: OnceLock<Open> = OnceLock::new();

/// Run documents' scripts with `open`'s engine, from now on in this
/// process. Set once; later calls are ignored.
pub fn set_scripts(open: Open) {
    let _first = OPEN.set(open);
}

/// The document's bytes as WTF-8 and the encoding they were in: a UTF-8
/// byte order mark, then the transport's charset, then the prescan's
/// `meta`, then windows-1252, as the encoding sniffing algorithm has it
/// (no parse started over by a late `meta`).
fn decode(body: &[u8], transport: Option<Encoding>) -> (Vec<u8>, Encoding) {
    let (body, bom) = match body.strip_prefix(b"\xef\xbb\xbf") {
        Some(rest) => (rest, Some(Encoding::Utf8)),
        None => (body, None),
    };
    let enc = bom.or(transport).or_else(|| prescan(body)).unwrap_or(Encoding::Windows1252);
    let mut out = Vec::with_capacity(body.len());
    Decoder::new(enc).decode(body, &mut out, true);
    (out, enc)
}

/// A document of `body` (`content_type` HTML) whose scripts run, when an
/// engine is registered; `commit` is its URL, whether that is masked,
/// and its status.
pub(crate) fn open(
    body: &[u8],
    content_type: &str,
    transport: Option<Encoding>,
    commit: (String, bool, u16),
    cookies: Option<Box<dyn Cookies>>,
    limit: Option<Duration>,
) -> Option<Scripting> {
    let open = OPEN.get()?;
    let essence = content_type.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    if essence == "text/plain" {
        return None;
    }
    let (html, encoding) = decode(body, transport);
    let (url, masked, status) = commit;
    // the parser runs the first scripts as it starts
    super::watch::stage("script");
    let page = open(&html, &url, cookies, limit);
    super::watch::stage("network");
    Some(Scripting { page, encoding, fetches: HashMap::new(), asked: 0, frames: HashMap::new(), frames_asked: 0, requests: ScriptFetches::default(), ran: 0, quiet_until: None, url, masked, navigation: None, status })
}

/// A document waiting for its scripts, and what its commit will say.
pub(crate) struct Scripting {
    pub(crate) page: Box<dyn ScriptPage>,
    encoding: Encoding,
    /// Network request id to script request id.
    fetches: HashMap<u64, u64>,
    asked: usize,
    /// Network request id to iframe document request id.
    frames: HashMap<u64, u64>,
    frames_asked: usize,
    /// The requests script made (`script_fetch.rs`).
    pub(crate) requests: ScriptFetches,
    /// How many tasks the last turn ran.
    pub(crate) ran: usize,
    /// Between requests, no turn for its tasks and timers before this:
    /// a page no wait drives is woken by them at most once a `QUIET`
    /// (`live.rs`), as a background tab's timers are; a response that
    /// arrives still wakes it at once.
    pub(crate) quiet_until: Option<Instant>,
    pub(crate) url: String,
    pub(crate) masked: bool,
    /// The navigation script asked for last, for the page to follow
    pub(crate) navigation: Option<ScriptNavigation>,
    status: u16,
}

impl Loader {
    /// The scripts stage: once the window has loaded, the DOM script
    /// left is parsed and waits for its stylesheets.
    pub(crate) fn scripts_step(&mut self, conn: &mut NetConn) -> std::io::Result<Option<Loaded>> {
        let Stage::Scripts(mut s) = std::mem::take(&mut self.stage) else { unreachable!("the scripts stage") };
        let base = s.url.clone();
        let until = self.turn_end();
        let loaded = s.advance(conn, &base, &mut self.inflight, until)?;
        self.script_notes.extend(s.page.take_notes());
        s.navigation = s.page.take_navigation().or(s.navigation.take());
        if !loaded {
            self.stage = Stage::Scripts(s);
            return Ok(None);
        }
        let (url, masked, status, encoding) = (s.url.clone(), s.masked, s.status, s.encoding);
        let parsed = Parsed { dom: s.take_dom(), encoding, url, masked, status };
        self.live = Some(s);
        self.request_sheets(conn, &parsed)?;
        self.stage = Stage::Sheets(Box::new(parsed));
        self.advance(conn)
    }
}

impl Scripting {
    /// Asks for the sources the page wants, hands it those that have
    /// arrived, and runs it once, for at most `TASKS_PER_TURN` tasks
    /// and until `until`; whether its `load` has fired. A fetch that fails at once queues a
    /// task the next call runs, so a page whose `error` handler adds
    /// another such script goes round once a call, and the request
    /// loop's deadline is checked between calls. `inflight` is the
    /// loader's, which the finished fetches leave.
    pub fn advance(&mut self, conn: &mut NetConn, base: &str, inflight: &mut Vec<(u64, Pending)>, until: Instant) -> std::io::Result<bool> {
        for (id, src) in self.page.requests() {
            match self.url_of(base, &src) {
                Some(u) if self.asked < MAX_SCRIPTS => {
                    let f = subresource(u.as_str(), base);
                    let net = conn.fetch(f)?;
                    inflight.push((net, Pending::new("script", "GET", u.as_str().to_owned())));
                    self.fetches.insert(net, id);
                    self.asked += 1;
                }
                _ => self.page.fetched(id, None),
            }
        }
        let done: Vec<u64> = self.fetches.keys().copied().filter(|n| inflight.iter().any(|(i, p)| i == n && p.is_done())).collect();
        for net in done {
            let id = self.fetches.remove(&net).expect("a script fetch");
            let i = inflight.iter().position(|(x, _)| *x == net).expect("its request");
            let (_, p) = inflight.remove(i);
            // a body of any status below 400 runs, its MIME type and
            // nosniff unchecked, read as UTF-8 whatever the charset
            let text = p.ok_body().map(String::from_utf8_lossy);
            self.page.fetched(id, text.as_deref());
        }
        self.frame_documents(conn, base, inflight)?;
        self.script_fetches(conn, inflight)?;
        super::watch::stage("script");
        let (loaded, ran) = self.page.run(TASKS_PER_TURN, until);
        self.ran = ran;
        super::watch::stage("network");
        Ok(loaded)
    }

    /// The iframe documents: asked for as the page's scripts are, and
    /// read as UTF-8 whatever the charset, at the URL they ended at.
    fn frame_documents(&mut self, conn: &mut NetConn, base: &str, inflight: &mut Vec<(u64, Pending)>) -> std::io::Result<()> {
        for (id, src) in self.page.frame_requests() {
            match self.url_of(base, &src) {
                Some(u) if self.frames_asked < MAX_FRAME_DOCUMENTS => {
                    let f = subresource(u.as_str(), base);
                    let net = conn.fetch(f)?;
                    inflight.push((net, Pending::new("frame", "GET", u.as_str().to_owned())));
                    self.frames.insert(net, id);
                    self.frames_asked += 1;
                }
                _ => self.page.frame_fetched(id, None),
            }
        }
        let done: Vec<u64> = self.frames.keys().copied().filter(|n| inflight.iter().any(|(i, p)| i == n && p.is_done())).collect();
        for net in done {
            let id = self.frames.remove(&net).expect("a frame fetch");
            let i = inflight.iter().position(|(x, _)| *x == net).expect("its request");
            let (_, p) = inflight.remove(i);
            let text = p.ok_body().map(String::from_utf8_lossy);
            self.page.frame_fetched(id, text.as_deref().map(|t| (p.final_url(), t)));
        }
        Ok(())
    }

    /// How long until the page has work: none, now, or its next timer.
    pub fn due(&self) -> Option<Duration> {
        self.page.due()
    }

    /// `src` against the document's URL; a `<base href>` is not read.
    fn url_of(&self, base: &str, src: &str) -> Option<Url> {
        let u = Url::parse(base).ok()?.join(src.trim()).ok()?;
        matches!(u.scheme(), "http" | "https").then_some(u)
    }

    /// Whether network request `id` is one the document or its script
    /// made: a script source, an iframe's document or a fetch.
    pub(crate) fn owns(&self, id: u64) -> bool {
        self.fetches.contains_key(&id) || self.frames.contains_key(&id) || self.requests.by_net.contains_key(&id)
    }

    /// The script ends, and `dom`, its document, stays the page's.
    pub(crate) fn close(self, dom: &mut Dom) {
        self.page.close(dom);
    }

    /// The loaded document, for the page; the script keeps a blank one
    /// until a turn gives it back.
    pub fn take_dom(&mut self) -> Dom {
        let mut dom = Dom::new();
        self.page.swap_dom(&mut dom);
        dom.trim();
        dom
    }
}

/// The document's URL as its subresource requests name it: no query or
/// fragment, which may hold what a form sent.
pub(crate) fn initiator(doc: &str) -> String {
    doc[..doc.find(['?', '#']).unwrap_or(doc.len())].to_owned()
}

/// The FETCH of a script, stylesheet or frame document of the document at
/// `doc`: no-cors and with credentials, as an element's own load is; the
/// network service sends no cookies with one to another origin.
pub(crate) fn subresource(url: &str, doc: &str) -> Frame {
    Frame::new(kind::FETCH).str(tag::URL, url).str(tag::INITIATOR, &initiator(doc)).num(tag::CREDENTIALS, 1).num(tag::MODE, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subresource_initiator_has_no_query() {
        let u = Url::parse("http://127.0.0.1:8/gate?user=al&pin=s3cret#top").unwrap();
        assert_eq!(initiator(u.as_str()), "http://127.0.0.1:8/gate");
    }
}
