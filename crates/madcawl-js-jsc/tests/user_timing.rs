//! User Timing: performance.mark, measure, the timeline's entries and
//! their clearing, on JavaScriptCore.

use madcawl_bindings::DomHost;
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

/// The result of `src` as a string, run after the page of `html` loaded.
fn run(html: &str, src: &str) -> String {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, html.as_bytes());
    while h.run_tasks(&mut e, 100) != 0 {}
    let url = DomString::from_wtf8(b"timing");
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
fn a_mark_is_buffered_and_returned() {
    let src = "var m = performance.mark('a', { startTime: 5, detail: { k: [1, 2] } });
var o = { k: [1] }; var n = performance.mark('b', { detail: o });
var all = performance.getEntries();
return [m instanceof PerformanceMark, m instanceof PerformanceEntry, m.name, m.entryType, m.startTime, m.duration,
  JSON.stringify(m.detail), m.detail === m.detail, n.detail !== o, n.detail.k.length, n.startTime >= 0,
  all.length, all.includes(m), performance.getEntriesByType('mark').length, performance.getEntriesByName('b')[0] === n,
  performance.getEntriesByName('b', 'measure').length, performance.getEntriesByType('resource').length,
  JSON.stringify(m.toJSON())].join('|');";
    assert_eq!(
        run("<p>", src),
        "true|true|a|mark|5|0|{\"k\":[1,2]}|true|true|1|true|2|true|2|true|0|0|{\"name\":\"a\",\"entryType\":\"mark\",\"startTime\":5,\"duration\":0}"
    );
}

#[test]
fn a_mark_refuses_what_the_standard_refuses() {
    let src = "var out = [];
for (const f of [() => performance.mark('navigationStart'), () => performance.mark('x', { startTime: -1 }),
  () => performance.mark('x', { startTime: NaN }), () => performance.mark('x', { detail: () => 1 }),
  () => performance.mark('x', 3), () => performance.mark()]) {
  try { f(); out.push('none'); } catch (x) { out.push(x.name); }
}
out.push(new PerformanceMark('c', { startTime: 1 }).startTime, performance.getEntries().length);
return out.join();";
    assert_eq!(run("<p>", src), "SyntaxError,TypeError,TypeError,DataCloneError,TypeError,TypeError,1,0");
}

#[test]
fn a_measure_spans_marks_times_and_options() {
    let src = "performance.mark('s', { startTime: 10 }); performance.mark('e', { startTime: 25 });
performance.mark('s', { startTime: 12 });
const d = (m) => m.startTime + ':' + m.duration;
var out = [d(performance.measure('m1', 's', 'e')), d(performance.measure('m2', { start: 's', end: 30 })),
  d(performance.measure('m3', { start: 4, duration: 6 })), d(performance.measure('m4', { duration: 5, end: 'e' })),
  d(performance.measure('m5', 'navigationStart', 'e')), JSON.stringify(performance.measure('m6', { start: 1, end: 2, detail: [3] }).detail)];
var m0 = performance.measure('m0'); out.push(m0.startTime, m0.duration >= 0, m0 instanceof PerformanceMeasure, m0.entryType);
out.push(performance.getEntriesByType('measure').map((m) => m.name).join(' '));
return out.join('|');";
    assert_eq!(run("<p>", src), "12:13|12:18|4:6|20:5|0:25|[3]|0|true|true|measure|m5 m0 m6 m3 m1 m2 m4");
}

#[test]
fn a_measure_refuses_what_the_standard_refuses() {
    let src = "var out = [];
for (const f of [() => performance.measure('x', 'nope'), () => performance.measure('x', { start: 1 }, 'e'),
  () => performance.measure('x', { detail: 1 }), () => performance.measure('x', { start: 1, duration: 1, end: 2 }),
  () => performance.measure('x', { start: -1 }), () => performance.measure('x', 'domComplete')]) {
  try { f(); out.push('none'); } catch (x) { out.push(x.name); }
}
return out.join();";
    assert_eq!(run("<p>", src), "SyntaxError,TypeError,TypeError,TypeError,TypeError,InvalidAccessError");
}

#[test]
fn clearing_drops_by_kind_and_name() {
    let src = "for (const n of ['a', 'b', 'a']) performance.mark(n); performance.measure('a'); performance.measure('c');
var out = [performance.getEntries().length];
performance.clearMarks('a'); out.push(performance.getEntriesByType('mark').length, performance.getEntriesByName('a').length);
performance.clearMeasures(); out.push(performance.getEntriesByType('measure').length);
performance.clearMarks(); out.push(performance.getEntries().length);
return out.join();";
    assert_eq!(run("<p>", src), "5,1,1,0,0");
}

#[test]
fn the_timeline_keeps_the_last_entries_up_to_its_limit() {
    let src = "for (let i = 0; i < 1100; i++) performance.mark('m' + i, { startTime: i, detail: i });
var all = performance.getEntries();
return [all.length, all[0].name, all[1023].name, all[1023].detail, performance.getEntriesByName('m10').length].join();";
    assert_eq!(run("<p>", src), "1024,m76,m1099,1099,0");
}
