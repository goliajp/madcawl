//! `document.readyState` with its `readystatechange` events, `title` and
//! `defaultView`, and `compatMode`, on JavaScriptCore.

use madcawl_bindings::DomHost;
use madcawl_dom::Dom;
use madcawl_js::{Control, Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

/// A loaded page of `html`, and the result of `src` run after it as a
/// string.
fn run(html: &str, src: &str) -> String {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, html.as_bytes());
    while h.run_tasks(&mut e, 100) != 0 {}
    assert!(h.is_loaded());
    let url = DomString::from_wtf8(b"state");
    let realm = h.realm;
    let src = format!("String((function () {{ {src} }})())");
    let r = e.evaluate(&mut h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()));
    let mut b = Vec::new();
    e.to_string(&mut h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.close(&mut e);
    String::from_utf8(b).unwrap()
}

#[test]
fn ready_state_moves_with_loading_and_says_so() {
    let html = "<script>var log = [document.readyState];
document.addEventListener('readystatechange', () => log.push('change:' + document.readyState));
document.addEventListener('DOMContentLoaded', () => log.push('dcl:' + document.readyState));
window.addEventListener('load', () => log.push('load:' + document.readyState));</script><p>x";
    assert_eq!(run(html, "return log.join();"), "loading,change:interactive,dcl:interactive,change:complete,load:complete");
}

#[test]
fn title_reads_and_writes_the_title_element() {
    let html = "<head><title>  a \n b\t</title></head><body>";
    let src = "var out = [document.title]; document.title = ' x  y '; out.push(document.title, document.querySelector('title').textContent);
return out.join('|');";
    assert_eq!(run(html, src), "a b|x y| x  y ");
    let src = "var out = [JSON.stringify(document.title)]; document.title = 't';
out.push(document.title, document.head.lastChild.localName, document.querySelectorAll('title').length);
var t = document.querySelector('title'); t.parentNode.removeChild(t); document.documentElement.removeChild(document.head); document.title = 'u'; out.push(JSON.stringify(document.title));
return out.join('|');";
    assert_eq!(run("<head><meta></head><body>", src), "\"\"|t|title|1|\"\"");
}

#[test]
fn default_view_is_the_window() {
    assert_eq!(run("<p>", "return [document.defaultView === window, document.defaultView === globalThis].join();"), "true,true");
}

#[test]
fn a_ready_state_listener_stopped_by_the_time_limit_does_not_stop_loading() {
    let mut e = Jsc::new();
    e.set_time_limit(Some(std::time::Duration::from_millis(200))).unwrap();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    h.use_virtual_time();
    let html = "<script>var log = [];
document.addEventListener('readystatechange', () => { log.push('rs:' + document.readyState); if (document.readyState == 'interactive') for (;;) {} });
document.addEventListener('DOMContentLoaded', () => log.push('dcl'));
window.addEventListener('load', () => log.push('load'));</script><script defer src=d.js></script><p>x";
    h.parse_document(&mut e, html.as_bytes());
    for _ in 0..100 {
        for (id, _) in h.take_script_requests() {
            h.script_fetched(id, Some(DomString::from_wtf8(b"log.push('defer')")));
        }
        if h.run_tasks(&mut e, 100) == 0 && h.is_loaded() {
            break;
        }
    }
    assert!(h.is_loaded());
    let notes: Vec<String> = h.take_notes().iter().map(ToString::to_string).collect();
    assert_eq!(notes, ["uncaught exception: script stopped: it ran past the time limit"]);
    let url = DomString::from_wtf8(b"state");
    let realm = h.realm;
    let r = e.evaluate(&mut h, realm, &DomString::from_wtf8(b"log.join()"), &madcawl_js::ScriptOrigin { url: &url, line: 1, column: 0 });
    let mut b = Vec::new();
    e.as_string(r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    assert_eq!(String::from_utf8(b).unwrap(), "rs:interactive,defer,dcl,rs:complete,load");
    h.close(&mut e);
}

#[test]
fn compat_mode_follows_the_quirks_mode_the_parser_set() {
    let mode = "return document.compatMode;";
    assert_eq!(run("<!doctype html><p>", mode), "CSS1Compat");
    assert_eq!(run("<p>", mode), "BackCompat");
    let limited = "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Transitional//EN\" \"http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd\"><p>";
    assert_eq!(run(limited, mode), "CSS1Compat", "limited quirks");
}

#[test]
fn an_iframe_document_has_its_own_compat_mode() {
    let html = "<p><iframe srcdoc='<!doctype html><p>x'></iframe>";
    let src = "const d = document.querySelector('iframe').contentDocument; return [document.compatMode, d.compatMode].join();";
    assert_eq!(run(html, src), "BackCompat,CSS1Compat");
}

#[test]
fn a_windowless_document_has_no_focus() {
    let src = "const d = document.querySelector('iframe').contentDocument; return [document.hasFocus(), d.hasFocus()].join();";
    assert_eq!(run("<iframe srcdoc='<p>x'></iframe>", src), "false,false");
}

#[test]
fn a_document_tells_its_url_and_encoding() {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    assert!(h.set_url("https://a.test/x?y#z"));
    h.set_encoding(madcawl_bindings::Encoding::ShiftJis);
    h.parse_document(&mut e, b"<iframe></iframe>");
    let src = "[document, document.querySelector('iframe').contentDocument, document.implementation.createHTMLDocument(),
        document.implementation.createDocument('urn:x', 'a')].map(d => [d.URL, d.documentURI === d.URL, d.characterSet, d.charset, d.inputEncoding]).join('|')";
    let (url, realm) = (DomString::from_wtf8(b"state"), h.realm);
    let r = e.evaluate(&mut h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    let mut b = Vec::new();
    e.to_string(&mut h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.close(&mut e);
    let blank = "about:blank,true,UTF-8,UTF-8,UTF-8";
    assert_eq!(String::from_utf8(b).unwrap(), format!("https://a.test/x?y#z,true,Shift_JIS,Shift_JIS,Shift_JIS|{blank}|{blank}|{blank}"));
}

#[test]
fn a_node_and_an_attr_tell_their_documents_base_url() {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    assert!(h.set_url("https://a.test/x?y#z"));
    h.parse_document(&mut e, b"<p id=a>t</p><iframe></iframe>");
    let src = "const p = document.querySelector('p'), f = document.querySelector('iframe').contentDocument;
        const o = document.implementation.createHTMLDocument();
        [document, p, p.firstChild, p.getAttributeNode('id'), document.createAttribute('b'), f, f.body,
            o.body].map(n => n.baseURI).join('|')";
    let (url, realm) = (DomString::from_wtf8(b"base"), h.realm);
    let r = e.evaluate(&mut h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    let mut b = Vec::new();
    e.to_string(&mut h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.close(&mut e);
    let u = "https://a.test/x?y#z";
    // an about:blank frame takes its parent's base URL; a document of no
    // navigable has its own URL, about:blank
    assert_eq!(String::from_utf8(b).unwrap(), format!("{u}|{u}|{u}|{u}|{u}|{u}|{u}|about:blank"));
}

#[test]
fn an_attr_on_no_element_belongs_to_the_document_that_made_it() {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    assert!(h.set_url("https://a.test/x"));
    h.parse_document(&mut e, b"<p>t</p>");
    let src = "const o = document.implementation.createHTMLDocument();
        const p = o.createElement('p');
        p.setAttribute('c', '1');
        const attrs = [o.createAttribute('b'), o.createAttributeNS('http://www.w3.org/1999/xlink', 'xlink:href'), o.createAttribute('b').cloneNode(),
            p.removeAttributeNode(p.getAttributeNode('c'))];
        const mine = document.createAttribute('b');
        document.querySelector('p').setAttributeNode(attrs[0]);
        return attrs.map(a => a.baseURI + ':' + (a.ownerDocument === (a.ownerElement ? document : o))).join('|')
            + '|' + mine.baseURI + ':' + (mine.ownerDocument === document)";
    let src = format!("(function () {{ {src} }})()");
    let (url, realm) = (DomString::from_wtf8(b"loose"), h.realm);
    let r = e.evaluate(&mut h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    let mut b = Vec::new();
    e.to_string(&mut h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.close(&mut e);
    let u = "https://a.test/x";
    // the first, set on an element of the main document, now belongs to it
    assert_eq!(String::from_utf8(b).unwrap(), format!("{u}:true|about:blank:true|about:blank:true|about:blank:true|{u}:true"));
}
