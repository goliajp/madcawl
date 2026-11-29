//! The window's Navigator on JavaScriptCore: what a site reads of the
//! browser at start-up.

use madcawl_bindings::DomHost;
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) test/1";

struct Page {
    e: Jsc,
    h: DomHost<Jsc>,
}

fn text(s: &DomString) -> String {
    let mut b = Vec::new();
    s.write_wtf8(&mut b);
    String::from_utf8(b).unwrap()
}

impl Page {
    fn new() -> Page {
        let mut e = Jsc::new();
        let mut h = DomHost::new(&mut e, Dom::new());
        assert!(h.set_url("https://a.test/"));
        h.set_user_agent(UA);
        h.install_window(&mut e);
        h.parse_document(&mut e, b"<!doctype html><p>x</p>");
        Page { e, h }
    }

    fn eval(&mut self, src: &str) -> String {
        let url = DomString::from_wtf8(b"test");
        let realm = self.h.realm;
        let r = self.e.evaluate(&mut self.h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
        assert!(!Jsc::is_thrown(r.get()), "{src} threw");
        let s = self.e.to_string(&mut self.h, r.get()).expect("a string");
        self.e.release(r);
        self.h.settle(&mut self.e);
        text(&s)
    }

    fn close(self) {
        let Page { mut e, h } = self;
        h.close(&mut e);
    }
}

#[test]
fn navigator_id_reports_the_user_agent_in_the_webkit_compatibility_mode() {
    let mut p = Page::new();
    let id = "['appCodeName', 'appName', 'appVersion', 'platform', 'product', 'productSub', 'userAgent', 'vendor', 'vendorSub']\
              .map((k) => k + '=' + navigator[k]).join('|')";
    let want = format!(
        "appCodeName=Mozilla|appName=Netscape|appVersion={}|platform=MacIntel|product=Gecko|productSub=20030107|userAgent={UA}|vendor=Apple Computer, Inc.|vendorSub=",
        UA.strip_prefix("Mozilla/").unwrap()
    );
    assert_eq!(p.eval(id), want);
    p.close();
}

#[test]
fn a_host_given_no_user_agent_reports_the_empty_string() {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    let mut p = Page { e, h };
    assert_eq!(p.eval("JSON.stringify([navigator.userAgent, navigator.appVersion])"), r#"["",""]"#);
    p.close();
}

#[test]
fn languages_is_one_frozen_array_that_starts_with_language() {
    let mut p = Page::new();
    assert_eq!(p.eval("navigator.language"), "en-US");
    let read = "var l = navigator.languages; [Array.isArray(l), Object.isFrozen(l), l === navigator.languages, l.length, l[0] === navigator.language].join()";
    assert_eq!(p.eval(read), "true,true,true,1,true");
    assert_eq!(p.eval("'use strict'; try { navigator.languages.push('fr'); 'pushed' } catch (x) { x.name }"), "TypeError");
    // the host keeps the array when script holds none
    p.eval("l = null; var w = new WeakRef(navigator.languages); 0");
    p.e.collect_now();
    assert_eq!(p.eval("w.deref() === navigator.languages"), "true");
    p.close();
}

#[test]
fn the_other_members_report_an_online_mac_with_no_plugins_touch_or_pdf_viewer() {
    let mut p = Page::new();
    let read = "[navigator.onLine, navigator.javaEnabled(), navigator.pdfViewerEnabled, navigator.maxTouchPoints, navigator.webdriver].join()";
    assert_eq!(p.eval(read), "true,false,false,0,true");
    let n: u32 = p.eval("navigator.hardwareConcurrency").parse().unwrap();
    assert_eq!(n as usize, std::thread::available_parallelism().unwrap().get());
    assert_eq!(p.eval("Navigator.prototype.javaEnabled.length"), "0");
    let own = "['userAgent', 'languages', 'webdriver', 'hardwareConcurrency'].map((k) => typeof Object.getOwnPropertyDescriptor(Navigator.prototype, k).get).join()";
    assert_eq!(p.eval(own), "function,function,function,function");
    assert_eq!(p.eval("try { Object.getOwnPropertyDescriptor(Navigator.prototype, 'userAgent').get.call({}) } catch (x) { x.name }"), "TypeError");
    p.close();
}
