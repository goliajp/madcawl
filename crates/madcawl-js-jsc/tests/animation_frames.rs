//! `requestAnimationFrame` and `cancelAnimationFrame` on the frame
//! clock of a page with no display, on JavaScriptCore: its period, the
//! host's switch that stops it, and the bound on callbacks waiting.

use std::time::Duration;

use madcawl_bindings::DomHost;
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

/// A loaded page of `html` on virtual time.
fn page(html: &str) -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, html.as_bytes());
    while !h.is_loaded() {
        assert_ne!(h.run_tasks(&mut e, 1), 0, "the page loads");
    }
    (e, h)
}

/// The result of the function body `src` as a string.
fn eval(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let url = DomString::from_wtf8(b"frames");
    let realm = h.realm;
    let src = format!("String((function () {{ {src} }})())");
    let r = e.evaluate(h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()));
    let mut b = Vec::new();
    e.to_string(h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.settle(e);
    String::from_utf8(b).unwrap()
}

#[test]
fn callbacks_waiting_run_together_and_new_ones_wait_a_frame() {
    let (mut e, mut h) = page("<p>");
    assert!(h.next_work_in().is_none(), "a page that asks for no frame is never woken for one");
    let src = "window.log = []; window.times = [];
const a = requestAnimationFrame(function (t) { 'use strict'; log.push('a', this === undefined, typeof t); times.push(t);
  requestAnimationFrame((t) => { log.push('c'); times.push(t); requestAnimationFrame((t) => times.push(t)); }); });
const b = requestAnimationFrame((t) => { log.push('b'); times.push(t); });
return [a > 0, b === a + 1, requestAnimationFrame.length, cancelAnimationFrame.length].join();";
    assert_eq!(eval(&mut e, &mut h, src), "true,true,1,1");
    assert_eq!(h.run_tasks(&mut e, 1), 1, "one frame runs both");
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "a,true,number,b");
    while h.run_tasks(&mut e, 1) != 0 {}
    // the times are on a 0.1 ms grid that a double holds only nearly, so
    // 227.7 - 127.7 is 99.99999999999999: compare whole tenths
    let src = "const tenths = (i) => Math.round((times[i] - times[i - 1]) * 10);
return [log.join(), times[0] === times[1], tenths(2) >= 1000, tenths(3) >= 1000, times.length].join('|');";
    assert_eq!(eval(&mut e, &mut h, src), "a,true,number,b,c|true|true|true|4");
    assert!(h.next_work_in().is_none(), "the clock stops with no callback waiting");
    assert_eq!(h.event_loop().pending(), 0);
    h.close(&mut e);
}

/// The waits between the frames of a callback that asks for itself
/// again until it ran ten times, in milliseconds.
fn frame_waits(e: &mut Jsc, h: &mut DomHost<Jsc>) -> Vec<u64> {
    eval(e, h, "window.n = 0; const f = () => { if (++n < 10) requestAnimationFrame(f); }; requestAnimationFrame(f); return '';");
    let mut waits = Vec::new();
    while let Some(d) = h.next_work_in() {
        waits.push(d / 1_000_000);
        assert_eq!(h.run_tasks(e, 1), 1);
    }
    assert_eq!(eval(e, h, "return n;"), "10");
    waits
}

#[test]
fn a_frame_is_no_sooner_than_the_hosts_period_after_the_last() {
    let (mut e, mut h) = page("<p>");
    let waits = frame_waits(&mut e, &mut h);
    assert_eq!(waits[0], 0);
    assert!(waits[1..].iter().all(|&ms| ms == 100), "ten frames a second with no display: {waits:?}");
    h.set_frame_period(&mut e, Duration::from_millis(16));
    let waits = frame_waits(&mut e, &mut h);
    assert!(waits[1..].iter().all(|&ms| ms == 16), "{waits:?}");
    h.close(&mut e);
}

#[test]
fn stopped_frames_wake_nothing_and_run_once_started_again() {
    let (mut e, mut h) = page("<p>");
    eval(&mut e, &mut h, "window.log = []; requestAnimationFrame(() => log.push('one')); return '';");
    h.set_frames_stopped(&mut e, true);
    assert!(h.next_work_in().is_none(), "a pane no one sees is not woken for a frame");
    eval(&mut e, &mut h, "requestAnimationFrame(() => log.push('two')); return '';");
    assert!(h.next_work_in().is_none());
    assert_eq!(h.event_loop().pending(), 0);
    h.set_frames_stopped(&mut e, false);
    while h.run_tasks(&mut e, 1) != 0 {}
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "one,two", "both wait for the next frame");
    h.close(&mut e);
}

#[test]
fn callbacks_waiting_are_bounded_and_a_frame_runs_them_all_in_order() {
    let (mut e, mut h) = page("<p>");
    let src = "window.log = []; const ids = []; for (let i = 0; i < 4096; i++) ids.push(requestAnimationFrame(() => log.push(i)));
let over; try { requestAnimationFrame(() => {}); } catch (x) { over = x.name; }
for (let i = 1; i < 4096; i += 2) cancelAnimationFrame(ids[i]);
const later = requestAnimationFrame(() => log.push('later'));
return over;";
    assert_eq!(eval(&mut e, &mut h, src), "TypeError");
    assert_eq!(h.run_tasks(&mut e, 1), 1, "one frame");
    let src = "return [log.length, log[0], log[1], log[2048], log.every((v, i) => v === 2 * i)].join();";
    assert_eq!(eval(&mut e, &mut h, src), "2049,0,2,later,false");
    let src = "return [log.slice(0, 2048).every((v, i) => v === 2 * i), requestAnimationFrame(() => {}) > 0].join();";
    assert_eq!(eval(&mut e, &mut h, src), "true,true", "room again once they ran");
    h.close(&mut e);
}

#[test]
fn cancelled_callbacks_do_not_run_even_within_the_frame() {
    let (mut e, mut h) = page("<p>");
    let src = "window.log = []; var later;
requestAnimationFrame(() => { log.push('a'); cancelAnimationFrame(later); });
const gone = requestAnimationFrame(() => log.push('gone'));
later = requestAnimationFrame(() => log.push('later'));
requestAnimationFrame(() => log.push('d'));
cancelAnimationFrame(gone); cancelAnimationFrame(12345); cancelAnimationFrame('x');
return '';";
    eval(&mut e, &mut h, src);
    while h.run_tasks(&mut e, 1) != 0 {}
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "a,d");
    h.close(&mut e);
}

#[test]
fn a_callback_that_throws_is_reported_and_the_rest_run() {
    let (mut e, mut h) = page("<p>");
    let src = "window.log = []; var out = [];
requestAnimationFrame(() => { throw new Error('x'); });
requestAnimationFrame(() => { log.push('after'); Promise.resolve().then(() => log.push('micro')); });
requestAnimationFrame(() => log.push('last'));
for (const v of [undefined, 1, {}]) { try { requestAnimationFrame(v); out.push('none'); } catch (x) { out.push(x.name); } }
try { requestAnimationFrame(); } catch (x) { out.push(x.name); }
return out.join();";
    assert_eq!(eval(&mut e, &mut h, src), "TypeError,TypeError,TypeError,TypeError");
    let before = h.reported;
    while h.run_tasks(&mut e, 1) != 0 {}
    assert_eq!(h.reported, before + 1);
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "after,micro,last");
    h.close(&mut e);
}

#[test]
fn a_window_that_goes_takes_its_callbacks() {
    let (mut e, mut h) = page("<body>");
    let src = "window.log = []; var f = document.body.appendChild(document.createElement('iframe')), w = f.contentWindow;
w.requestAnimationFrame(() => log.push('child'));
const mine = requestAnimationFrame(() => log.push('top'));
w.cancelAnimationFrame(mine);
f.remove();
return '';";
    eval(&mut e, &mut h, src);
    while h.run_tasks(&mut e, 1) != 0 {}
    assert_eq!(eval(&mut e, &mut h, "return log.join();"), "top", "a window cancels only its own");
    assert!(h.next_work_in().is_none());
    h.close(&mut e);
}

#[test]
fn closing_the_page_gives_back_the_callbacks_waiting() {
    let (mut e, mut h) = page("<p>");
    eval(&mut e, &mut h, "const o = { big: new Array(1000).fill(1) }; requestAnimationFrame(() => o); return '';");
    assert_eq!(h.event_loop().pending(), 1, "the frame clock's timer");
    h.close(&mut e);
}

#[test]
fn stopped_frames_past_the_bound_coalesce_instead_of_throwing() {
    let (mut e, mut h) = page("<p>");
    h.set_frames_stopped(&mut e, true);
    let src = "window.log = []; for (let i = 0; i < 4096; i++) requestAnimationFrame(() => log.push(i));
const f = () => log.push('f');
const a = requestAnimationFrame(() => log.push('new')), b = requestAnimationFrame(f), c = requestAnimationFrame(f);
return [a > 0, b === a + 1, c === b].join();";
    assert_eq!(eval(&mut e, &mut h, src), "true,true,true", "no TypeError while stopped");
    h.set_frames_stopped(&mut e, false);
    assert_eq!(h.run_tasks(&mut e, 1), 1, "one frame");
    let src = "return [log.length, log[0], log[4093], log[4094], log[4095]].join();";
    assert_eq!(eval(&mut e, &mut h, src), "4096,2,4095,new,f", "the two oldest gave way and f ran once");
    h.close(&mut e);
}
