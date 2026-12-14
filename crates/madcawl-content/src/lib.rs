//! The engine the content process runs documents' scripts on, picked
//! here and nowhere else: the system engine of `madcawl-js-jsc`, until
//! torajs-engine replaces it. A document gets an isolate of its own, as
//! one live host per isolate requires, which lives as long as the page
//! keeps the document.

mod returns;
mod startup;

pub use startup::entry_points;

use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};

use madcawl_bindings::{CookieStore, Credentials, Device, DomHost, Encoding, FetchResponse, LinkKey, MAX_NOTES, Mode, Navigation, Note, Redirect};
use madcawl_dom::Dom;
use madcawl_js::Control;
use madcawl_js_jsc::Jsc;
use madcawl_shell::serve::cookies::Cookies;
use madcawl_shell::serve::script_fetch::{self, ScriptFetch, ScriptResponse};
use madcawl_shell::serve::scripts::{FrameFetch, ScriptNavigation, ScriptPage};
use madcawl_str::DomString;

pub struct JscPage {
    /// Dropped by hand, before the memory it held is given back.
    e: ManuallyDrop<Jsc>,
    /// `None` once closed.
    h: Option<DomHost<Jsc>>,
    /// Note lines not taken yet.
    notes: Vec<String>,
    /// The last navigation script asked for, not taken yet.
    navigation: Option<ScriptNavigation>,
    /// Linked stylesheets that came or failed, whose links' events the
    /// next turn fires
    sheets: Vec<(LinkKey, bool)>,
}

/// The page's cookie jar as `document.cookie` reaches it.
struct Jar(Box<dyn Cookies>);

impl CookieStore for Jar {
    fn cookies(&mut self, url: &str) -> String {
        self.0.get(url)
    }

    fn set_cookie(&mut self, url: &str, line: &str) {
        self.0.set(url, line);
    }

    fn idle(&mut self) {
        self.0.idle();
    }
}

/// A document of WTF-8 `html`, decoded from `encoding`, with its scripts run on that engine,
/// parsed as far as its scripts let it, each stopped once it has run
/// for `limit` at a stretch, for a viewport of `viewport` CSS px.
pub fn open(html: &[u8], encoding: Encoding, url: &str, cookies: Option<Box<dyn Cookies>>, limit: Option<Duration>, viewport: (f32, f32)) -> Box<dyn ScriptPage> {
    let mut e = Jsc::new();
    e.set_time_limit(limit).expect("an isolate with the watchdog");
    let mut h = DomHost::new(&mut e, Dom::new());
    // a URL the network service fetched always parses
    let parsed = h.set_url(url);
    debug_assert!(parsed, "a document URL that does not parse");
    h.set_encoding(encoding);
    h.set_user_agent(madcawl_net::USER_AGENT);
    if let Some(c) = cookies {
        h.set_cookie_store(Box::new(Jar(c)));
    }
    h.set_viewport(device(viewport));
    h.install_window(&mut e);
    h.fetch_markup_sheets();
    h.parse_document(&mut e, html);
    h.cookies_idle();
    returns::after_use(h.next_work_in().map(Duration::from_nanos));
    Box::new(JscPage { e: ManuallyDrop::new(e), h: Some(h), notes: Vec::new(), navigation: None, sheets: Vec::new() })
}

/// What media queries are evaluated against, as the document is styled.
fn device((width, height): (f32, f32)) -> Device {
    Device { width: f64::from(width), height: f64::from(height), ..Device::default() }
}

impl JscPage {
    /// The host's notes since the last call, navigations apart from the
    /// lines, the last navigation winning.
    fn sort_notes(&mut self) {
        let notes = self.host().1.take_notes();
        for n in notes {
            match n {
                Note::Navigation(n) => self.navigation = Some(navigation(n)),
                n => self.notes.push(n.to_string()),
            }
        }
        let over = self.notes.len().saturating_sub(MAX_NOTES);
        self.notes.drain(..over);
    }

    fn host(&mut self) -> (&mut Jsc, &mut DomHost<Jsc>) {
        (&mut self.e, self.h.as_mut().expect("a host until the page closes"))
    }
}

impl ScriptPage for JscPage {
    fn requests(&mut self) -> Vec<(u64, String)> {
        let (_, h) = self.host();
        h.take_script_requests().into_iter().map(|(id, src)| (id, text(&src))).collect()
    }

    fn fetched(&mut self, id: u64, source: Option<&str>) {
        let (_, h) = self.host();
        h.script_fetched(id, source.map(|s| DomString::from_wtf8(s.as_bytes())));
    }

    fn frame_requests(&mut self) -> Vec<FrameFetch> {
        let (_, h) = self.host();
        let asked = h.take_frame_requests(madcawl_net::cookie::site_of);
        asked.into_iter().map(|r| FrameFetch { id: r.id, url: r.url, site_for_cookies: r.site_for_cookies }).collect()
    }

    fn frame_fetched(&mut self, id: u64, response: Option<(&str, &str)>) {
        let (_, h) = self.host();
        h.frame_fetched(id, response.map(|(url, text)| (url, text.as_bytes())));
    }

    fn fetches(&mut self) -> Vec<ScriptFetch> {
        let (_, h) = self.host();
        h.take_fetches()
            .into_iter()
            .map(|r| {
                let credentials = match r.credentials {
                    Credentials::Omit => script_fetch::Credentials::Omit,
                    Credentials::SameOrigin => script_fetch::Credentials::SameOrigin,
                    Credentials::Include => script_fetch::Credentials::Include,
                };
                let mode = match r.mode {
                    Mode::Cors => script_fetch::Mode::Cors,
                    Mode::SameOrigin => script_fetch::Mode::SameOrigin,
                };
                let redirect = match r.redirect {
                    Redirect::Follow => script_fetch::Redirect::Follow,
                    Redirect::Error => script_fetch::Redirect::Error,
                    Redirect::Manual => script_fetch::Redirect::Manual,
                };
                let (id, what, method, url, headers, body, initiator) = (r.id, r.destination, r.method, r.url, r.headers, r.body, r.initiator);
                ScriptFetch { id, what, method, url, headers, body, initiator, credentials, mode, redirect }
            })
            .collect()
    }

    fn fetch_done(&mut self, id: u64, response: Option<ScriptResponse>) {
        let (_, h) = self.host();
        let r = response.map(|r| FetchResponse { status: r.status, status_text: r.status_text, url: r.url, headers: r.headers, body: r.body, cors: r.cors });
        h.fetch_done(id, r);
    }

    fn aborted(&mut self) -> Vec<u64> {
        let (_, h) = self.host();
        h.take_aborted_fetches()
    }

    fn run(&mut self, max: usize, until: Instant) -> (bool, usize) {
        let sheets = std::mem::take(&mut self.sheets);
        let (e, h) = self.host();
        for (key, ok) in &sheets {
            h.sheet_loaded(e, key, *ok);
        }
        let mut ran = 0;
        while ran < max && (ran == 0 || Instant::now() < until) {
            if h.run_tasks(e, 1) == 0 {
                break;
            }
            ran += 1;
        }
        h.cookies_idle();
        let loaded = h.is_loaded();
        if ran > 0 || !sheets.is_empty() {
            returns::after_use(self.due());
        }
        (loaded, ran)
    }

    fn due(&self) -> Option<Duration> {
        let h = self.h.as_ref().expect("a host until the page closes");
        let fire = (!self.sheets.is_empty()).then_some(0);
        fire.or(h.next_work_in()).map(Duration::from_nanos)
    }

    fn sheet_requests(&mut self) -> Vec<LinkKey> {
        self.host().1.take_sheet_requests()
    }

    fn sheet_came(&mut self, key: &LinkKey, bytes: &[u8], opaque: bool) {
        self.host().1.add_linked_sheet(key.clone(), bytes.to_vec(), opaque);
    }

    fn sheets_loaded(&mut self, done: &[(LinkKey, bool)]) {
        self.sheets.extend_from_slice(done);
    }

    fn take_notes(&mut self) -> Vec<String> {
        self.sort_notes();
        std::mem::take(&mut self.notes)
    }

    fn take_navigation(&mut self) -> Option<ScriptNavigation> {
        self.sort_notes();
        self.navigation.take()
    }

    fn swap_dom(&mut self, dom: &mut Dom) {
        let (_, h) = self.host();
        std::mem::swap(&mut h.dom, dom);
    }

    fn key(&mut self, target: madcawl_dom::NodeId) {
        let (e, h) = self.host();
        h.fire_key(e, target);
        returns::after_use(self.due());
    }

    fn resize(&mut self, size: (f32, f32)) {
        self.host().1.set_viewport(device(size));
    }

    fn set_frames_stopped(&mut self, stopped: bool) {
        let (e, h) = self.host();
        h.set_frames_stopped(e, stopped);
        returns::after_use(self.due());
    }

    fn close(mut self: Box<Self>, dom: &mut Dom) {
        let mut h = self.h.take().expect("a host until the page closes");
        std::mem::swap(&mut h.dom, dom);
        *dom = h.into_dom(&mut self.e);
    }
}

impl Drop for JscPage {
    fn drop(&mut self) {
        if let Some(h) = self.h.take() {
            h.close(&mut self.e);
        }
        // SAFETY: the host that used the isolate is gone, and nothing
        // reaches the field after this
        unsafe { ManuallyDrop::drop(&mut self.e) };
        returns::after_use(None);
    }
}

fn navigation(n: Navigation) -> ScriptNavigation {
    match n {
        Navigation::Assign(url) => ScriptNavigation::Go { url, replace: false },
        Navigation::Replace(url) => ScriptNavigation::Go { url, replace: true },
        Navigation::Reload => ScriptNavigation::Reload,
        Navigation::Traverse(d) => ScriptNavigation::Traverse(d),
    }
}

fn text(s: &DomString) -> String {
    let mut b = Vec::new();
    s.write_wtf8(&mut b);
    String::from_utf8_lossy(&b).into_owned()
}
