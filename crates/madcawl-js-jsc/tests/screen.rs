//! The window's Screen and its view members on JavaScriptCore: a
//! windowless page's screen and window are its viewport.

use madcawl_bindings::{Device, DomHost};
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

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

const SCREEN: &str = "['availWidth', 'availHeight', 'width', 'height', 'colorDepth', 'pixelDepth'].map((k) => screen[k]).join()";
const VIEW: &str = "[innerWidth, innerHeight, outerWidth, outerHeight, devicePixelRatio].join()";

#[test]
fn the_screen_is_the_viewport_with_a_depth_of_24() {
    let mut p = Page::new();
    assert_eq!(p.eval("[typeof screen, screen instanceof Screen, screen === screen, window.screen.availWidth > 0].join()"), "object,true,true,true");
    assert_eq!(p.eval(SCREEN), "1280,800,1280,800,24,24");
    p.h.set_viewport(Device { width: 500.4, height: 399.6, scale: 2.0, ..Device::default() });
    assert_eq!(p.eval(SCREEN), "500,400,500,400,24,24");
    assert_eq!(p.eval("try { Object.getOwnPropertyDescriptor(Screen.prototype, 'width').get.call({}) } catch (x) { x.name }"), "TypeError");
    p.close();
}

#[test]
fn the_window_reads_its_size_and_scale_from_the_viewport_at_each_read() {
    let mut p = Page::new();
    assert_eq!(p.eval(VIEW), "1280,800,1280,800,1");
    p.h.set_viewport(Device { width: 640.0, height: 480.0, scale: 2.0, ..Device::default() });
    assert_eq!(p.eval(VIEW), "640,480,640,480,2");
    assert_eq!(p.eval("typeof Object.getOwnPropertyDescriptor(window, 'innerWidth').get"), "function");
    p.close();
}
