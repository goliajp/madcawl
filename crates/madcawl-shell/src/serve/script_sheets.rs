//! The stylesheets in the markup of a document whose scripts run: each is
//! asked for as the parser meets it, alongside the scripts' sources, on
//! the page's connection and in the mode its `crossorigin` asks for
//! (`sheet_fetch.rs`), at most `MAX_SHEETS` a document, each `href` and
//! mode once; a `data:` one is decoded in place of a fetch, and one past
//! the cap, or of a scheme not fetched, fails at once. A sheet that
//! comes is handed to the script at once, so its
//! links have their `sheet` by their `load`, and the window's `load`
//! waits for every one to come or fail; then the document is the page's,
//! with the sheets that came.

use std::collections::{HashMap, HashSet};

use madcawl_css::style::LinkKey;
use madcawl_net::Url;

use super::doc::Parsed;
use super::loader::{Loaded, Loader, MAX_SHEETS, Pending, Stage};
use super::net::NetConn;
use super::scripts::Scripting;
use super::sheet_fetch::{SheetAt, opaque, sheet_at, sheet_request};

/// What a scripted document asked for of its markup's stylesheets.
#[derive(Default)]
pub(crate) struct ScriptSheets {
    /// Network request id to the sheet it fetches, while in flight
    asked: HashMap<u64, LinkKey>,
    /// How many were asked for
    count: usize,
    /// The sheets that came, those of them whose response was opaque,
    /// and those that failed, as many as the markup asked for at most
    got: HashMap<LinkKey, Vec<u8>>,
    opaque: HashSet<LinkKey>,
    pub(crate) failed: Vec<LinkKey>,
}

impl ScriptSheets {
    pub(super) fn owns(&self, id: u64) -> bool {
        self.asked.contains_key(&id)
    }
}

impl Loader {
    /// The scripts stage: once the window has loaded, which waited for
    /// the markup's stylesheets, the document script left commits with
    /// them.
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
        let (got, opaque) = (std::mem::take(&mut s.sheets.got), std::mem::take(&mut s.sheets.opaque));
        self.live = Some(s);
        Ok(Some(Loaded::Committed(Box::new(parsed), got, opaque)))
    }
}

impl Scripting {
    /// Asks for the stylesheets the parser met, and hands the page those
    /// that came.
    pub(super) fn markup_sheets(&mut self, conn: &mut NetConn, base: &str, inflight: &mut Vec<(u64, Pending)>) -> std::io::Result<()> {
        let mut done = Vec::new();
        let home = Url::parse(base).ok();
        for key in self.page.sheet_requests() {
            let at = match &home {
                _ if self.sheets.count == MAX_SHEETS => SheetAt::Fails,
                Some(b) => sheet_at(b, &key.href),
                None => SheetAt::Fails,
            };
            match at {
                SheetAt::Net(u) => {
                    let id = conn.fetch(sheet_request(key.cors, u.as_str(), base))?;
                    inflight.push((id, Pending::new("stylesheet", "GET", u.as_str().to_owned())));
                    self.sheets.asked.insert(id, key);
                    self.sheets.count += 1;
                }
                SheetAt::Data(body) => {
                    self.page.sheet_came(&key, &body, false);
                    self.sheets.got.insert(key.clone(), body);
                    self.sheets.count += 1;
                    done.push((key, true));
                }
                SheetAt::Fails => {
                    self.sheets.failed.push(key.clone());
                    done.push((key, false));
                }
            }
        }
        let came: Vec<u64> = self.sheets.asked.keys().copied().filter(|n| inflight.iter().any(|(i, p)| i == n && p.is_done())).collect();
        for net in came {
            let key = self.sheets.asked.remove(&net).expect("a stylesheet fetch");
            let i = inflight.iter().position(|(x, _)| *x == net).expect("its request");
            let (_, p) = inflight.remove(i);
            let ok = p.failed.is_none() && p.status.is_some_and(|s| s < 400);
            if ok {
                let opaque = opaque(&p, &self.url);
                self.page.sheet_came(&key, &p.body, opaque);
                if opaque {
                    self.sheets.opaque.insert(key.clone());
                }
                self.sheets.got.insert(key.clone(), p.body);
            } else {
                self.sheets.failed.push(key.clone());
            }
            done.push((key, ok));
        }
        if !done.is_empty() {
            self.page.sheets_loaded(&done);
        }
        Ok(())
    }
}
