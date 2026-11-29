//! The window's `localStorage` and `sessionStorage` on JavaScriptCore,
//! as a page's script uses them.

use madcawl_bindings::DomHost;
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

/// A loaded page at `url`, and the result of `src` run in it as a
/// string.
fn run(url: &str, src: &str) -> String {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    assert!(h.set_url(url));
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, b"<!doctype html><p>x");
    while h.run_tasks(&mut e, 100) != 0 {}
    let name = DomString::from_wtf8(b"storage");
    let realm = h.realm;
    let src = format!("String((function () {{ {src} }})())");
    let r = e.evaluate(&mut h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &name, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()), "{src} threw");
    let mut b = Vec::new();
    e.to_string(&mut h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.close(&mut e);
    String::from_utf8(b).unwrap()
}

#[test]
fn items_are_set_read_listed_and_removed() {
    let src = "const s = localStorage, out = [s instanceof Storage, s === localStorage, s.length, s.getItem('a')];
               s.setItem('a', 1); s.setItem('b', 'two'); s.setItem('a', 'one');
               out.push(s.length, s.getItem('a'), s.key(0), s.key(1), s.key(2), s.b, Object.keys(s).join('+'));
               s.c = 3; out.push(s.getItem('c'), 'c' in s, delete s.c, s.getItem('c'));
               s.removeItem('a'); out.push(s.length, s.getItem('a')); s.clear(); out.push(s.length);
               return out.join();";
    assert_eq!(run("https://a.test/", src), "true,true,0,,2,one,a,b,,two,a+b,3,true,true,,1,,0");
}

#[test]
fn an_item_named_as_a_method_leaves_the_method() {
    let src = "localStorage.setItem('getItem', 'x'); localStorage.setItem('length', 'y');
               return [typeof localStorage.getItem, localStorage.getItem('getItem'), localStorage.length].join();";
    assert_eq!(run("https://a.test/", src), "function,x,2");
}

#[test]
fn the_two_areas_are_apart() {
    let src = "localStorage.setItem('k', 'l'); sessionStorage.setItem('k', 's');
               return [localStorage.getItem('k'), sessionStorage.getItem('k'), sessionStorage.length].join();";
    assert_eq!(run("https://a.test/", src), "l,s,1");
}

#[test]
fn an_item_past_the_quota_is_refused() {
    let src = "const big = 'x'.repeat(5 * 1024 * 1024 - 1); localStorage.setItem('k', big);
               let name; try { localStorage.setItem('j', 'yy') } catch (x) { name = x.name }
               return [name, localStorage.length, localStorage.getItem('k').length].join();";
    assert_eq!(run("https://a.test/", src), "QuotaExceededError,1,5242879");
}

#[test]
fn a_document_of_an_opaque_origin_has_no_storage() {
    let src = "try { localStorage; return 'no exception' } catch (x) { return x.name }";
    assert_eq!(run("about:blank", src), "SecurityError");
    assert_eq!(run("data:text/html,x", src), "SecurityError");
    let session = "try { sessionStorage; return 'no exception' } catch (x) { return x.name }";
    assert_eq!(run("data:text/html,x", session), "SecurityError");
}

#[test]
fn a_local_file_has_both_areas() {
    let src = "localStorage.setItem('k', 'l'); sessionStorage.setItem('k', 's');
               return [localStorage.getItem('k'), sessionStorage.getItem('k'), localStorage.length].join();";
    assert_eq!(run("file:///Users/a/page.html", src), "l,s,1");
    assert_eq!(run("file://host/share/page.html", "return localStorage.length"), "0");
}

#[test]
fn a_name_the_prototype_chain_has_is_no_visible_item() {
    let src = "const s = localStorage;
               for (const k of ['toString', 'valueOf', 'hasOwnProperty', 'constructor', '__proto__', 'added', 'plain']) s.setItem(k, 'item');
               Object.prototype.added = 'proto';
               const out = [typeof s.toString, typeof s.hasOwnProperty, s.constructor === Storage, s.added, s.plain,
                            Object.keys(s).join('+'), Object.getOwnPropertyNames(s).join('+'), JSON.stringify(s)];
               out.push(delete s.added, s.getItem('added'), s.length);
               delete Object.prototype.added;
               out.push(s.added, Object.keys(s).length);
               return out.join();";
    assert_eq!(run("https://a.test/", src), r#"function,function,true,proto,item,plain,plain,{"plain":"item"},true,item,7,item,2"#);
}

#[test]
fn a_proxy_on_the_prototype_chain_may_use_the_storage_from_its_trap() {
    let src = "const s = localStorage; s.setItem('a', '1'); s.setItem('b', '2');
               const seen = [];
               const trap = new Proxy({}, { has(t, k) { seen.push(k + '=' + s.getItem('a')); s.setItem('c', '3'); return k === 'b'; } });
               Object.setPrototypeOf(Storage.prototype, trap);
               const out = [s.a, s.b, Object.keys(s).sort().join('+')];
               Object.setPrototypeOf(Storage.prototype, Object.prototype);
               return out.concat(seen.length > 0, s.length).join();";
    assert_eq!(run("https://a.test/", src), "1,,a+c,true,3");
}
