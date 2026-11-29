//! The errors the host throws on JavaScriptCore, and what the host
//! reports of an exception no script caught: a wrong `this` names the
//! member and what it was called on, a host error is placed at the
//! script that called the host, and a report carries the stack.

use madcawl_bindings::{DomHost, Note, ScriptError};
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
        h.parse_document(&mut e, b"<!doctype html><body><p a=1>x</p>");
        Page { e, h }
    }

    fn eval(&mut self, src: &str) -> String {
        let url = DomString::from_wtf8(b"https://a.test/x.js");
        let realm = self.h.realm;
        let r = self.e.evaluate(&mut self.h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
        assert!(!Jsc::is_thrown(r.get()), "{src} threw");
        let s = self.e.to_string(&mut self.h, r.get()).expect("a string");
        self.e.release(r);
        self.h.settle(&mut self.e);
        text(&s)
    }

    fn uncaught(&mut self, src: &str) -> ScriptError {
        let url = DomString::from_wtf8(b"https://a.test/s.js");
        self.h.run_script(&mut self.e, &DomString::from_wtf8(src.as_bytes()), &url);
        let mut notes = self.h.take_notes().into_iter();
        match (notes.next(), notes.next()) {
            (Some(Note::Exception(x)), None) => x,
            n => panic!("one exception, not {n:?}"),
        }
    }

    fn close(self) {
        let Page { mut e, h } = self;
        h.close(&mut e);
    }
}

#[test]
fn a_wrong_this_names_the_member_and_what_it_was_called_on() {
    let mut p = Page::new();
    p.eval("var m = (f) => { try { f(); return 'no exception' } catch (x) { return x.name + ': ' + x.message } };
            var desc = (o, k) => Object.getOwnPropertyDescriptor(o, k); var b = document.body; 0");
    let on = "illegal invocation:";
    for (src, want) in [
        ("b.appendChild.call({}, b)", "Node.appendChild called on Object"),
        ("b.appendChild.call(window, b)", "Node.appendChild called on Window"),
        ("b.appendChild.call(b.firstChild.attributes, b)", "Node.appendChild called on NamedNodeMap"),
        ("Node.prototype.firstChild", "Node.firstChild getter called on Object"),
        ("desc(Node.prototype, 'childNodes').get.call(b.firstChild.getAttributeNode('a'))", "Node.childNodes getter called on Attr"),
        ("desc(Node.prototype, 'textContent').set.call(() => 0, 'x')", "Node.textContent setter called on Function"),
        ("desc(Event.prototype, 'type').get.call(b)", "Event.type getter called on HTMLBodyElement"),
        ("EventTarget.prototype.addEventListener.call({}, 'x', null)", "EventTarget.addEventListener called on Object"),
    ] {
        assert_eq!(p.eval(&format!("m(() => {src})")), format!("TypeError: {on} {want}"), "{src}");
    }
    p.close();
}

#[test]
fn a_host_error_is_placed_at_the_script_that_called_the_host() {
    let mut p = Page::new();
    let src = "function f() {\n  return document.body.appendChild.call({}, null);\n}
               var x; try { f() } catch (e) { x = e }
               var frames = x.stack.split('\\n');
               [x.sourceURL, x.line, frames.length, frames[1].startsWith('f@https://a.test/x.js:2:'), Object.keys(x).length,
                Object.getOwnPropertyDescriptor(x, 'line').enumerable].join()";
    assert_eq!(p.eval(src), "https://a.test/x.js,2,3,true,0,false", "the stack starts at the host function");
    let src = "var y; try { eval('\\n\\ndocument.body.appendChild(1)') } catch (e) { y = e } [y.sourceURL, y.line, y.stack.split('\\n')[1]].join()";
    assert_eq!(p.eval(src), "https://a.test/x.js,1,eval code@", "eval code has no place: its caller's is taken");
    p.close();
}

#[test]
fn an_uncaught_exception_carries_its_stack_and_says_when_its_code_has_no_url() {
    let mut p = Page::new();
    let x = p.uncaught("function g() { document.body.appendChild.call({}, null) }\ng()");
    let shown = x.to_string();
    assert!(shown.starts_with("TypeError: illegal invocation: Node.appendChild called on Object @https://a.test/s.js:1:"), "{shown}");
    assert!(shown.contains(" stack: @[native code] < g@https://a.test/s.js:1:"), "{shown}");
    assert!(shown.contains(" < global code@https://a.test/s.js:2:"), "{shown}");
    let x = p.uncaught("eval('\\nnull.x')");
    assert_eq!((x.source.as_str(), x.line), ("", 2));
    assert!(x.to_string().contains(" @(eval or new Function):2:"), "{x}");
    assert!(x.stack.starts_with("eval code@ < eval@[native code] < global code@https://a.test/s.js:1:"), "{}", x.stack);
    let x = p.uncaught("new Function('null.x')()");
    assert!(x.to_string().contains(" @(eval or new Function):"), "{x}");
    assert!(x.stack.starts_with("anonymous@ < global code@https://a.test/s.js:1:"), "{}", x.stack);
    p.close();
}

#[test]
fn an_interface_called_without_new_is_placed_at_its_caller_and_no_helper_frame_shows() {
    let mut p = Page::new();
    let src = "var x; try { Event('x') } catch (e) { x = e }
               [x.name, x.message, x.sourceURL, x.line, x.stack.includes('madcawl:helpers')].join()";
    assert_eq!(p.eval(src), "TypeError,Illegal constructor,https://a.test/x.js,1,false");
    let x = p.uncaught("\nEvent()");
    assert_eq!((x.source.as_str(), x.line), ("https://a.test/s.js", 2), "{x}");
    assert!(!x.stack.contains("madcawl:helpers"), "{}", x.stack);
    p.close();
}
