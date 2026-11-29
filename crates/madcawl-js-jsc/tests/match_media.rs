//! window.matchMedia on JavaScriptCore: what a MediaQueryList says of
//! its query against the host's viewport, the `change` it gets when a
//! new viewport flips it, and which lists the host holds for that.

use madcawl_bindings::{Device, DomHost};
use madcawl_dom::Dom;
use madcawl_js::{Deadline, Engine, ScriptOrigin, Step};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

fn page() -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, b"<body>");
    while h.run_tasks(&mut e, 100) != 0 {}
    (e, h)
}

fn eval(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let url = DomString::from_wtf8(b"match-media");
    let realm = h.realm;
    let src = format!("String((function () {{ try {{ {src} }} catch (x) {{ return 'threw ' + x; }} }})())");
    let r = e.evaluate(h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()), "{src} threw: {:?}", h.take_notes());
    let mut b = Vec::new();
    e.to_string(h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.settle(e);
    String::from_utf8(b).unwrap()
}

fn collect(e: &mut Jsc, h: &mut DomHost<Jsc>) {
    for _ in 0..3 {
        std::hint::black_box([0u8; 512 * 1024]);
        e.collect_now();
        while h.collect(e, Deadline::Work(u32::MAX)) != Step::Done {}
    }
}

fn viewport(width: f64, height: f64) -> Device {
    Device { width, height, ..Device::default() }
}

#[test]
fn a_list_serializes_its_query_and_matches_it_against_the_viewport() {
    let (mut e, mut h) = page();
    h.set_viewport(Device { scale: 2.0, ..viewport(1000.0, 700.0) });
    let src = "globalThis.m = (q) => { const l = matchMedia(q); return l.media + '=' + l.matches; };
return [m('(MIN-WIDTH:900px)'), m('(max-width: 600px)'), m('(min-width: 60em)'), m('(min-height: 701px)'),
  m('screen and (orientation: landscape)'), m('only screen and (max-width: 999px)'), m('not print'),
  m('not all and (min-width: 2000px)'), m('print, (width >= 1000px)'), m('(prefers-color-scheme: dark)'),
  m('(prefers-color-scheme: light)'), m('(prefers-reduced-motion: no-preference)'), m('(prefers-reduced-motion)'),
  m('(hover: hover) and (pointer: fine)'), m('(any-pointer: coarse)'), m('(min-resolution: 2dppx)'),
  m('(-webkit-min-device-pixel-ratio: 1.5)'), m('(display-mode: browser)'), m('(display-mode: standalone)'),
  m('(frobnicate)'), m('(min-width: 1px) and (bogus: 3)'), m('foo bar baz'), m('')].join(' | ');";
    let want = [
        "(min-width: 900px)=true", "(max-width: 600px)=false", "(min-width: 60em)=true", "(min-height: 701px)=false",
        "screen and (orientation: landscape)=true", "only screen and (max-width: 999px)=false", "not print=true",
        "not all and (min-width: 2000px)=true", "print, (width >= 1000px)=true", "(prefers-color-scheme: dark)=false",
        "(prefers-color-scheme: light)=true", "(prefers-reduced-motion: no-preference)=true", "(prefers-reduced-motion)=false",
        "(hover: hover) and (pointer: fine)=true", "(any-pointer: coarse)=false", "(min-resolution: 2dppx)=true",
        "(-webkit-min-device-pixel-ratio: 1.5)=true", "(display-mode: browser)=true", "(display-mode: standalone)=false",
        "(frobnicate)=false", "(min-width: 1px) and (bogus: 3)=false", "not all=false", "=true",
    ];
    assert_eq!(eval(&mut e, &mut h, src), want.join(" | "));
    h.set_viewport(Device { dark: true, ..viewport(500.0, 900.0) });
    let src = "return [matchMedia('(prefers-color-scheme: dark)').matches, matchMedia('(orientation: portrait)').matches,
  m('(max-width: 600px)'), typeof matchMedia, matchMedia.length].join();";
    assert_eq!(eval(&mut e, &mut h, src), "true,true,(max-width: 600px)=true,function,1");
    let src = "const l = matchMedia('all');
return [l instanceof MediaQueryList, l instanceof EventTarget, l !== matchMedia('all'), Object.prototype.toString.call(l),
  'onchange' in l, l.onchange, Object.keys(MediaQueryList.prototype).join(' ')].join();";
    assert_eq!(eval(&mut e, &mut h, src), "true,true,true,[object MediaQueryList],true,,media matches onchange addListener removeListener");
    assert_eq!(eval(&mut e, &mut h, "return matchMedia();"), "threw TypeError: not enough arguments");
    assert!(eval(&mut e, &mut h, "return new MediaQueryList();").starts_with("threw TypeError"));
    h.close(&mut e);
}

#[test]
fn a_new_viewport_fires_change_at_each_list_it_flipped_in_a_task() {
    let (mut e, mut h) = page();
    let src = "globalThis.log = [];
const narrow = globalThis.narrow = matchMedia('(max-width: 600px)'), wide = matchMedia('(min-width: 400px)');
narrow.addEventListener('change', (ev) => log.push('l:' + ev.type + ev.matches + ev.media + ev.isTrusted + (ev.target === narrow)
  + (ev instanceof MediaQueryListEvent) + ev.bubbles + ev.cancelable));
narrow.onchange = function (ev) { log.push('h:' + (this === narrow) + ev.matches); };
const legacy = globalThis.legacy = (ev) => log.push('legacy:' + ev.matches); narrow.addListener(legacy); narrow.addListener(legacy); narrow.addListener(null);
wide.addListener((ev) => log.push('wide:' + ev.matches));
Promise.resolve().then(() => log.push('micro')); return 'ok';";
    assert_eq!(eval(&mut e, &mut h, src), "ok");
    h.set_viewport(viewport(1280.0, 800.0));
    assert_eq!(h.run_tasks(&mut e, 10), 0, "the same viewport queues nothing");
    h.set_viewport(viewport(500.0, 800.0));
    h.set_viewport(viewport(550.0, 800.0));
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "micro", "no change until its task runs");
    assert_eq!(h.run_tasks(&mut e, 10), 1, "one task for both viewports");
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "micro,l:changetrue(max-width: 600px)truetruetruefalsefalse,h:truetrue,legacy:true");
    let src = "log.length = 0; narrow.removeListener(legacy); narrow.onchange = null; return 'ok';";
    assert_eq!(eval(&mut e, &mut h, src), "ok");
    h.set_viewport(viewport(300.0, 800.0));
    h.run_tasks(&mut e, 10);
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "wide:false");
    h.set_viewport(viewport(1280.0, 800.0));
    h.run_tasks(&mut e, 10);
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "wide:false,l:changefalse(max-width: 600px)truetruetruefalsefalse,wide:true");
    let src = "const ev = new MediaQueryListEvent('change', { media: '(x)', matches: 1, bubbles: true });
return [ev.media, ev.matches, ev.bubbles, ev.isTrusted, new MediaQueryListEvent('y').media === ''].join();";
    assert_eq!(eval(&mut e, &mut h, src), "(x),true,true,false,true");
    h.close(&mut e);
}

#[test]
fn a_list_with_listeners_is_held_without_script_and_one_without_is_let_go() {
    let (mut e, mut h) = page();
    let src = "globalThis.log = []; for (let i = 0; i < 300; i++) matchMedia('(max-width: 600px)').onchange = (ev) => log.push(i);
for (let i = 0; i < 1000; i++) matchMedia('(max-width: 600px)').matches; return 'ok';";
    collect(&mut e, &mut h);
    let sides = h.side_objects();
    assert_eq!(eval(&mut e, &mut h, src), "ok");
    collect(&mut e, &mut h);
    assert!(h.side_objects() <= sides + 300 + 10, "{} side objects left of {sides}", h.side_objects());
    h.set_viewport(viewport(500.0, 800.0));
    h.run_tasks(&mut e, 10);
    assert_eq!(eval(&mut e, &mut h, "return [log.length, log[0], log[255]].join();"), "256,0,255", "the first 256 a window holds");
    let src = "log.length = 0; var f = document.body.appendChild(document.createElement('iframe'));
f.contentWindow.matchMedia('(min-width: 501px)').addEventListener('change', () => log.push('frame'));
f.remove(); return 'ok';";
    assert_eq!(eval(&mut e, &mut h, src), "ok");
    h.set_viewport(viewport(1280.0, 800.0));
    h.run_tasks(&mut e, 10);
    assert_eq!(eval(&mut e, &mut h, "return log.length + ',' + log.includes('frame');"), "256,false", "a gone window's lists are let go");
    h.close(&mut e);
}
