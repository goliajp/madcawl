#![allow(dead_code)]

//! A page whose module graphs are fetched through the embedder as the
//! network service would answer.

use std::collections::HashMap;

use madcawl_bindings::{Credentials, DomHost, FetchResponse, Mode, Note, ScriptError};
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

pub const BASE: &str = "https://a.test/dir/";

pub struct Page {
    pub e: Jsc,
    pub h: DomHost<Jsc>,
    /// URL to content type and body; another origin's file answers only
    /// when its entry says so, as the network service's CORS check does
    files: HashMap<String, (&'static str, String, bool)>,
    /// The module URLs asked for, in order
    pub asked: Vec<String>,
}

pub fn full(url: &str) -> String {
    if url.contains("://") { url.to_owned() } else { format!("{BASE}{url}") }
}

impl Page {
    pub fn new(html: &str, files: &[(&str, &str)]) -> Page {
        let mut e = Jsc::new();
        let mut h = DomHost::new(&mut e, Dom::new());
        assert!(h.set_url(&format!("{BASE}page")));
        h.install_window(&mut e);
        h.use_virtual_time();
        let mut p = Page { e, h, files: HashMap::new(), asked: Vec::new() };
        for (url, body) in files {
            let ty = if url.contains("plain") { "text/plain" } else { "text/javascript" };
            p.files.insert(full(url), (ty, (*body).to_owned(), url.contains("cors-ok")));
        }
        p.eval("globalThis.log = []; 0");
        p.h.parse_document(&mut p.e, html.as_bytes());
        p.run();
        p
    }

    fn answer(&self, url: &str) -> Option<FetchResponse> {
        let (ty, body, cors) = self.files.get(url)?;
        let other = !url.starts_with("https://a.test/");
        if other && !cors {
            return None;
        }
        let headers = vec![("Content-Type".to_owned(), ty.as_bytes().to_vec())];
        Some(FetchResponse { status: 200, status_text: "OK".into(), url: url.into(), headers, body: body.as_bytes().to_vec(), cors: other })
    }

    /// Run tasks and answer requests until nothing is left to do.
    fn run(&mut self) {
        loop {
            while self.h.run_tasks(&mut self.e, 100) != 0 {}
            let (fetches, scripts) = (self.h.take_fetches(), self.h.take_script_requests());
            if fetches.is_empty() && scripts.is_empty() {
                return;
            }
            for r in fetches {
                assert_eq!((r.destination, r.mode, r.credentials), ("module", Mode::Cors, Credentials::SameOrigin), "{}", r.url);
                assert_eq!((r.method.as_str(), r.initiator.as_deref()), ("GET", Some("https://a.test/dir/page")));
                self.asked.push(r.url.clone());
                let a = self.answer(&r.url);
                self.h.fetch_done(r.id, a);
            }
            for (id, src) in scripts {
                let src = full(&madcawl_bindings_text(&src));
                let body = self.files.get(&src).map(|f| DomString::from_wtf8(f.1.as_bytes()));
                self.h.script_fetched(id, body);
            }
        }
    }

    pub fn eval(&mut self, src: &str) -> String {
        let url = DomString::from_wtf8(b"test");
        let realm = self.h.realm;
        let r = self.e.evaluate(&mut self.h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
        assert!(!Jsc::is_thrown(r.get()), "{src} threw");
        let s = self.e.to_string(&mut self.h, r.get()).expect("a string");
        self.e.release(r);
        self.h.settle(&mut self.e);
        madcawl_bindings_text(&s)
    }

    pub fn log(&mut self) -> String {
        self.eval("log.join(' ')")
    }

    pub fn errors(&mut self) -> Vec<ScriptError> {
        let notes = self.h.take_notes().into_iter();
        notes.filter_map(|n| if let Note::Exception(x) = n { Some(x) } else { None }).collect()
    }

    pub fn close(self) {
        let Page { mut e, h, .. } = self;
        h.close(&mut e);
    }
}

pub fn madcawl_bindings_text(s: &DomString) -> String {
    let mut b = Vec::new();
    s.write_wtf8(&mut b);
    String::from_utf8(b).unwrap()
}
