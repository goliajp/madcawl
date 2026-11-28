//! ReadableStream and WritableStream on JavaScriptCore: chunks through a
//! default reader, pulls and backpressure, cancel and errors, a writer's
//! writes handed to its sink one at a time, pipes, and the streams going
//! with what script holds of them.

use madcawl_bindings::DomHost;
use madcawl_dom::Dom;
use madcawl_js::{Deadline, Engine, ScriptOrigin, Step};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

fn page() -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    assert!(h.set_url("https://a.test/"));
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, b"<body>");
    while h.run_tasks(&mut e, 100) != 0 {}
    (e, h)
}

/// The result of `src` as a string, or what it threw.
fn eval(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let url = DomString::from_wtf8(b"streams");
    let realm = h.realm;
    let src = format!("String((function () {{ try {{ {src} }} catch (x) {{ return 'threw ' + x.name + ': ' + x.message; }} }})())");
    let r = e.evaluate(h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()), "{src} threw");
    let mut b = Vec::new();
    e.to_string(h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.settle(e);
    String::from_utf8(b).unwrap()
}

/// Run `src`, then the tasks and timers it leaves, and give back `log`.
fn log_of(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let got = eval(e, h, &format!("window.log = []; {src}; return 'ok';"));
    assert_eq!(got, "ok");
    while h.run_tasks(e, 100) != 0 {}
    eval(e, h, "return log.join('|');")
}

#[inline(never)]
fn scrub() {
    let pad = [0u8; 512 * 1024];
    std::hint::black_box(&pad);
}

fn collect(e: &mut Jsc, h: &mut DomHost<Jsc>) {
    scrub();
    e.collect_now();
    while h.collect(e, Deadline::Work(u32::MAX)) != Step::Done {}
}

#[test]
fn the_interfaces_are_there_with_native_members() {
    let (mut e, mut h) = page();
    let src = "return [typeof ReadableStream.prototype.pipeTo, String(ReadableStream.prototype.pipeTo).includes('[native code]'),
  ReadableStream.prototype.pipeTo.length, ReadableStream.prototype.pipeThrough.length, Object.prototype.toString.call(new ReadableStream()),
  typeof WritableStream, typeof ReadableStreamDefaultReader, typeof WritableStreamDefaultWriter,
  (() => { try { new ReadableStreamDefaultController(); } catch (x) { return x.name; } })(),
  new (class extends ReadableStream {})() instanceof ReadableStream].join();";
    assert_eq!(eval(&mut e, &mut h, src), "function,true,1,1,[object ReadableStream],function,function,function,TypeError,true");
    h.close(&mut e);
}

#[test]
fn chunks_queued_at_start_are_read_in_order_then_done() {
    let (mut e, mut h) = page();
    let src = "const s = new ReadableStream({ start(c) { log.push('start:' + c.desiredSize); c.enqueue('a'); c.enqueue('b'); log.push('size:' + c.desiredSize); c.close(); } });
const r = s.getReader(); log.push('locked:' + s.locked);
r.closed.then(() => log.push('closed'));
const step = () => r.read().then(x => { log.push(x.done ? 'done' : 'chunk:' + x.value); if (!x.done) step(); });
step();";
    let want = "start:1|size:-1|locked:true|chunk:a|closed|chunk:b|done";
    assert_eq!(log_of(&mut e, &mut h, src), want);
    h.close(&mut e);
}

#[test]
fn pull_is_called_while_the_queue_wants_chunks_and_waits_on_its_promise() {
    let (mut e, mut h) = page();
    let src = "let n = 0;
const s = new ReadableStream({ pull(c) { log.push('pull:' + c.desiredSize); return new Promise(res => setTimeout(() => { c.enqueue(++n); if (n == 3) c.close(); res(); }, 5)); } },
  { highWaterMark: 2, size() { return 1; } });
const r = s.getReader();
const step = () => r.read().then(x => { log.push(x.done ? 'done' : 'chunk:' + x.value); if (!x.done) step(); });
setTimeout(step, 50);";
    let want = "pull:2|pull:1|pull:1|chunk:1|chunk:2|chunk:3|done";
    assert_eq!(log_of(&mut e, &mut h, src), want);
    h.close(&mut e);
}

#[test]
fn cancel_release_and_errors_reach_the_source_and_the_reads() {
    let (mut e, mut h) = page();
    let src = "const s = new ReadableStream({ cancel(why) { log.push('cancel:' + why); return new Promise(res => setTimeout(res, 1)); } });
const r = s.getReader();
r.read().then(x => log.push('read:' + x.done));
r.cancel('bye').then(v => log.push('cancelled:' + v));
const t = new ReadableStream(); const q = t.getReader();
q.read().catch(x => log.push('released:' + x.name)); q.closed.catch(x => log.push('closed:' + x.name)); q.releaseLock();
log.push('unlocked:' + t.locked + ':' + (q.read() instanceof Promise));
let ctl; const u = new ReadableStream({ start(c) { ctl = c; } }); const w = u.getReader();
w.read().catch(x => log.push('errored:' + x)); w.closed.catch(x => log.push('closed:' + x)); ctl.error('boom');
log.push('desired:' + ctl.desiredSize);
try { ctl.enqueue(1); } catch (x) { log.push('enqueue:' + x.name); }
new ReadableStream().cancel().then(() => log.push('plain cancel'));
s.cancel().catch(x => log.push('locked cancel:' + x.name));
try { new ReadableStream({}, { highWaterMark: -1 }); } catch (x) { log.push('hwm:' + x.name); }
try { new ReadableStream({ type: 'bytes' }); } catch (x) { log.push('bytes:' + x.name); }
try { new ReadableStream({ start() { throw new SyntaxError('s'); } }); } catch (x) { log.push('start:' + x.name); }";
    let want = "cancel:bye|unlocked:false:true|desired:null|enqueue:TypeError|hwm:RangeError|bytes:TypeError|start:SyntaxError|read:true|closed:TypeError|released:TypeError|closed:boom|errored:boom|locked cancel:TypeError|plain cancel|cancelled:undefined";
    assert_eq!(log_of(&mut e, &mut h, src), want);
    h.close(&mut e);
}

#[test]
fn a_writer_hands_its_sink_one_write_at_a_time_then_closes() {
    let (mut e, mut h) = page();
    let src = "const ws = new WritableStream({
  start() { log.push('start'); },
  write(chunk, c) { log.push('write:' + chunk); return new Promise(res => setTimeout(res, 3)); },
  close() { log.push('sink close'); } }, { highWaterMark: 2 });
const w = ws.getWriter(); log.push('desired:' + w.desiredSize + ':' + ws.locked);
w.write('a').then(() => log.push('wrote a')); w.write('b'); log.push('after two:' + w.desiredSize);
w.write('c'); log.push('after three:' + w.desiredSize);
w.ready.then(() => log.push('ready'));
w.close().then(() => log.push('closed'));
w.closed.then(() => log.push('writer closed'));
w.write('d').catch(x => log.push('late:' + x.name));";
    let want = "start|desired:2:true|after two:0|after three:-1|write:a|ready|late:TypeError|write:b|wrote a|write:c|sink close|closed|writer closed";
    assert_eq!(log_of(&mut e, &mut h, src), want);
    h.close(&mut e);
}

#[test]
fn an_abort_errors_the_writable_and_reaches_the_sink() {
    let (mut e, mut h) = page();
    let src = "const ws = new WritableStream({ write() { return new Promise(res => setTimeout(res, 5)); }, abort(why) { log.push('sink abort:' + why); } });
const w = ws.getWriter();
w.write(1).then(() => log.push('first written'));
w.write(2).catch(x => log.push('second:' + x));
setTimeout(() => {
  w.abort('stop').then(() => log.push('aborted'));
  w.closed.catch(x => log.push('closed:' + x)); w.ready.catch(x => log.push('ready:' + x));
}, 1);
const early = new WritableStream({ abort(why) { log.push('early abort:' + why); } }).getWriter();
early.write(0).catch(x => log.push('never written:' + x)); early.abort('now');
const bad = new WritableStream({ write() { throw 'bad write'; } }).getWriter();
bad.write(1).catch(x => log.push('write rejected:' + x)); bad.closed.catch(x => log.push('bad closed:' + x));";
    let want = "early abort:now|never written:now|write rejected:bad write|bad closed:bad write|ready:stop|sink abort:stop|first written|second:stop|aborted|closed:stop";
    assert_eq!(log_of(&mut e, &mut h, src), want);
    h.close(&mut e);
}

#[test]
fn pipe_to_moves_every_chunk_then_closes_the_destination() {
    let (mut e, mut h) = page();
    let src = "const got = [];
const rs = new ReadableStream({ start(c) { ['a', 'b', 'c'].forEach(x => c.enqueue(x)); c.close(); } });
const ws = new WritableStream({ write(x) { got.push(x); return new Promise(res => setTimeout(res, 1)); }, close() { log.push('dest closed:' + got.join('')); } }, { highWaterMark: 1 });
rs.pipeTo(ws).then(v => log.push('piped:' + v + ':' + rs.locked + ws.locked));
log.push('locked:' + rs.locked + ws.locked);
const e1 = new ReadableStream({ start(c) { c.error('src broke'); } });
const w1 = new WritableStream({ abort(r) { log.push('dest aborted:' + r); } });
e1.pipeTo(w1).catch(x => log.push('pipe failed:' + x));
const r2 = new ReadableStream({ cancel(r) { log.push('src cancelled:' + r); } });
const w2 = new WritableStream({ start(c) { c.error('dest broke'); } });
r2.pipeTo(w2, { preventCancel: false }).catch(x => log.push('pipe2 failed:' + x));
new ReadableStream().pipeTo({}).catch(x => log.push('not writable:' + x.name));";
    let want = "locked:truetrue|dest aborted:src broke|src cancelled:dest broke|not writable:TypeError|pipe failed:src broke|pipe2 failed:dest broke|dest closed:abc|piped:undefined:falsefalse";
    assert_eq!(log_of(&mut e, &mut h, src), want);
    h.close(&mut e);
}

#[test]
fn pipe_through_gives_the_pairs_readable() {
    let (mut e, mut h) = page();
    let src = "let ctl;
const readable = new ReadableStream({ start(c) { ctl = c; } });
const writable = new WritableStream({ write(x) { ctl.enqueue(x.toUpperCase()); }, close() { ctl.close(); } });
const src = new ReadableStream({ start(c) { c.enqueue('x'); c.enqueue('y'); c.close(); } });
const out = src.pipeThrough({ writable, readable });
log.push(out === readable);
const r = out.getReader();
const step = () => r.read().then(x => { log.push(x.done ? 'done' : x.value); if (!x.done) step(); });
step();
try { src.pipeThrough({ writable, readable }); } catch (x) { log.push('again:' + x.name); }";
    assert_eq!(log_of(&mut e, &mut h, src), "true|again:TypeError|X|Y|done");
    h.close(&mut e);
}

#[test]
fn streams_script_lets_go_of_are_freed_with_their_cycles() {
    let (mut e, mut h) = page();
    collect(&mut e, &mut h);
    let sides = h.side_objects();
    let src = "function readable() {
  let ctl; const s = new ReadableStream({ start(c) { ctl = c; c.enqueue({ s: null }); }, pull() { return ctl; } });
  const r = s.getReader(); r.read(); r.self = r; s.r = r; r.closed.then(() => s);
}
function writable() {
  const w = new WritableStream({ write() { return new Promise(() => {}); } }).getWriter(); w.write(w); w.w = w;
}
for (let i = 0; i < 100; i++) { readable(); if (i % 10 == 0) writable(); }
return 'ok';";
    assert_eq!(eval(&mut e, &mut h, src), "ok");
    while h.run_tasks(&mut e, 100) != 0 {}
    assert!(h.side_objects() >= sides + 330, "the loop made its streams: {}", h.side_objects());
    collect(&mut e, &mut h);
    collect(&mut e, &mut h);
    // a write the sink never settles keeps its stream until the window goes
    assert_eq!(h.side_objects(), sides + 30, "the ten writables whose sink never settles a write are left");
    h.close(&mut e);
}


#[test]
fn a_stream_of_a_window_that_goes_is_let_go_with_it() {
    let (mut e, mut h) = page();
    collect(&mut e, &mut h);
    let sides = h.side_objects();
    let src = "const f = document.body.appendChild(document.createElement('iframe')); const w = f.contentWindow;
window.s = new w.ReadableStream({ pull() { return new w.Promise(() => {}); } });
window.r = s.getReader(); r.read();
window.dest = new w.WritableStream({ write() { return new w.Promise(() => {}); } });
new w.ReadableStream({ start(c) { c.enqueue(1); } }).pipeTo(dest);
log.push(Object.getPrototypeOf(s) === w.ReadableStream.prototype);
f.remove();
log.push(s.locked);
const t = (p) => p.then(v => log.push('ok:' + v), x => log.push('no:' + x.name));
t(r.read().then(x => x.done)); t(r.cancel('x')); r.releaseLock();
log.push('after');";
    assert_eq!(log_of(&mut e, &mut h, src), "true|true|after|ok:true|ok:undefined");
    assert_eq!(eval(&mut e, &mut h, "window.s = window.r = window.dest = null; return 'ok';"), "ok");
    collect(&mut e, &mut h);
    collect(&mut e, &mut h);
    assert!(h.side_objects() <= sides + 2, "{} side objects left of {sides}", h.side_objects());
    h.close(&mut e);
}


#[test]
fn a_pipe_does_not_use_the_then_or_species_page_script_replaced() {
    let (mut e, mut h) = page();
    let src = "new ReadableStream().pipeTo(new WritableStream(), { signal: {} }).catch(x => log.push('signal:' + x.name));
const then = Promise.prototype.then;
window.calls = 0;
Promise.prototype.then = function (a, b) { calls++; return then.call(this, a, b); };
Object.defineProperty(Promise, Symbol.species, { get() { calls += 100; return Promise; } });
const got = [];
const rs = new ReadableStream({ start(c) { ['a', 'b', 'c'].forEach(x => c.enqueue(x)); c.close(); } });
const ws = new WritableStream({ write(x) { got.push(x); return new Promise(res => setTimeout(res, 1)); }, close() { log.push('closed:' + got.join('') + ':' + calls); } }, { highWaterMark: 1 });
rs.pipeTo(ws);
new ReadableStream({ start(c) { c.error('broke'); } }).pipeTo(new WritableStream());";
    assert_eq!(log_of(&mut e, &mut h, src), "signal:TypeError|closed:abc:0");
    h.close(&mut e);
}

#[test]
fn the_promises_streams_await_at_once_are_bounded() {
    let (mut e, mut h) = page();
    let src = "for (let i = 0; i < 70000; i++) {
  try { new ReadableStream({ start: () => new Promise(() => {}) }); } catch (x) { return 'threw ' + x.name + ' at ' + i; }
}
return 'never refused';";
    assert_eq!(eval(&mut e, &mut h, src), "threw RangeError at 65536");
    h.close(&mut e);
}
