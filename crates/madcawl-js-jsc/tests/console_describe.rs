//! What `console.warn` and `console.error` notes say of arguments that
//! are no errors, read without running page code, and which calls a
//! turn keeps, on JavaScriptCore.

use madcawl_bindings::{DomHost, Note};
use madcawl_dom::Dom;
use madcawl_js::{Engine, ScriptOrigin};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

/// A loaded page; `src` run in it and the tasks it queued; the notes it
/// left, as text.
fn notes_of(src: &str) -> Vec<String> {
    notes_in(Jsc::new(), src)
}

fn notes_in(mut e: Jsc, src: &str) -> Vec<String> {
    let mut h = DomHost::new(&mut e, Dom::new());
    assert!(h.set_url("https://a.test/"));
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, b"<!doctype html><body><p id=p>x</p></body>");
    while h.run_tasks(&mut e, 100) != 0 {}
    h.take_notes();
    let url = DomString::from_wtf8(b"test");
    let realm = h.realm;
    let r = e.evaluate(&mut h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()), "{src} threw");
    e.release(r);
    h.settle(&mut e);
    while h.run_tasks(&mut e, 100) != 0 {}
    let notes = h.take_notes().iter().map(Note::to_string).collect();
    h.close(&mut e);
    notes
}

const RECORD: &str = "globalThis.calls = 0; const record = () => { calls++; };
const traps = { get() { record() }, getOwnPropertyDescriptor() { record() }, ownKeys() { record(); return [] }, getPrototypeOf() { record() } };";

#[test]
fn an_object_shows_its_own_data_properties_two_levels_deep() {
    let src = format!(
        "{RECORD} console.warn('chunk', {{ a: 1, b: 's', c: {{ d: [1, {{ e: 2 }}], n: null }}, f() {{}}, get g() {{ record(); return 1 }},
         err: new TypeError('t'), [Symbol('k')]: 1, u: undefined }}, [true, 'x']);
         if (calls) console.error('a getter ran');"
    );
    assert_eq!(notes_of(&src), [r#"console.warn: chunk {a: 1, b: "s", c: {d: {…}, n: null}, f: a function, err: TypeError: t, u: undefined} [true, "x"]"#]);
}

#[test]
fn a_proxy_runs_no_trap_and_a_prototype_no_getter() {
    let src = format!(
        "{RECORD} Object.defineProperty(Object.prototype, 'value', {{ get() {{ record() }} }});
         Object.defineProperty(Array.prototype, '3', {{ get() {{ record() }} }});
         console.warn(new Proxy({{}}, traps), {{ p: new Proxy([], traps) }}, [1, 2]);
         if (calls) console.error(calls + ' page calls');"
    );
    assert_eq!(notes_of(&src), ["console.warn: an object {p: an object} [1, 2]"]);
}

#[test]
fn an_event_shows_its_type_and_target_and_a_node_its_name() {
    let src = "const ev = new Event('error'); document.getElementById('p').dispatchEvent(ev);
               console.error('Chunk load failed', ev, new Event('load'), document.body, document.body.firstChild.firstChild);";
    assert_eq!(notes_of(src), [r#"console.error: Chunk load failed Event type="error" target=<p> Event type="load" <body> #text"#]);
}

#[test]
fn an_object_shows_its_first_sixteen_keys_each_value_cut() {
    let src = "const o = {}; for (let i = 0; i < 20; i++) o['k' + i] = i; o.k0 = 'y'.repeat(300); console.warn(o);";
    let notes = notes_of(src);
    let note = &notes[0];
    assert!(note.contains(&format!("k0: \"{}…", "y".repeat(255))), "{note}");
    assert!(note.ends_with("k15: 15, …}"), "{note}");
    assert!(!note.contains("k16"), "{note}");
}

#[test]
fn a_turn_keeps_its_first_console_calls_and_never_drops_an_error_for_a_warning() {
    let notes = notes_of("for (let i = 0; i < 20; i++) console.warn('w' + i); console.error('late'); console.warn('after');");
    assert_eq!(notes.len(), 17, "{notes:?}");
    assert_eq!(notes[0], "console.warn: w0");
    assert_eq!(notes[14], "console.warn: w14");
    assert_eq!(notes[15], "console.error: late");
    assert_eq!(notes[16], "console: 6 more calls dropped");
}

#[test]
fn without_the_proxy_entry_point_every_object_is_an_object() {
    let mut e = Jsc::new();
    e.forget_proxy_target();
    assert_eq!(notes_in(e, "console.warn({ a: 1 }, [2], new Proxy({}, {}));"), ["console.warn: an object an object an object"]);
}

#[test]
fn a_typed_array_and_a_string_wrapper_show_their_first_indices() {
    let src = "console.warn(new Uint8Array([1, 2, 3]), new String('ab'), { t: new Int16Array(2) }, new Float64Array(20));
               const t0 = Date.now(); console.warn(new Uint8Array(10000000)); globalThis.ms = Date.now() - t0;
               if (ms > 1000) console.error('took ' + ms + ' ms');";
    let notes = notes_of(src);
    let zeros = |n: usize| vec!["0"; n].join(", ");
    assert_eq!(
        notes,
        [
            format!(r#"console.warn: Uint8Array(3) [1, 2, 3] String(2) ["a", "b"] {{t: Int16Array(2) [0, 0]}} Float64Array(20) [{}, …]"#, zeros(16)),
            format!("console.warn: Uint8Array(10000000) [{}, …]", zeros(16)),
        ]
    );
}

#[test]
fn the_dropped_count_never_takes_the_first_notes_place() {
    let src = "console.warn('first'); for (let i = 0; i < 20; i++) console.warn('w' + i);
               for (let i = 0; i < 16; i++) setTimeout(() => { throw new Error('e' + i) });";
    let notes = notes_of(src);
    assert_eq!(notes.len(), 33, "{notes:?}");
    assert_eq!(notes[0], "console.warn: first");
    assert!(notes[31].contains("e15"), "{notes:?}");
    assert_eq!(notes[32], "console: 5 more calls dropped");
}

#[test]
fn a_storage_is_described_by_its_items_without_a_trap_on_its_prototypes() {
    let src = format!(
        "{RECORD} localStorage.setItem('a', '1'); localStorage.setItem('toString', 't');
         Object.setPrototypeOf(Storage.prototype, new Proxy({{}}, {{ ...traps, has() {{ record(); return false }} }}));
         console.warn(localStorage, {{ s: sessionStorage }});
         Object.setPrototypeOf(Storage.prototype, Object.prototype);
         if (calls) console.error(calls + ' page calls');"
    );
    assert_eq!(notes_of(&src), [r#"console.warn: Storage {a: "1", toString: "t"} {s: Storage {}}"#]);
}

#[test]
fn the_first_console_note_outlives_the_oldest_of_later_notes() {
    let src = "setTimeout(() => { throw new Error('before') }); setTimeout(() => console.warn('first'));
               for (let i = 0; i < 40; i++) setTimeout(() => { throw new Error('e' + i) });
               setTimeout(() => { for (let i = 0; i < 20; i++) console.warn('w' + i); console.error('late') });";
    let notes = notes_of(src);
    assert_eq!(notes.len(), 33, "{notes:?}");
    assert_eq!(notes[0], "console.warn: first");
    assert!(notes[1].contains("e24"), "{notes:?}");
    assert_eq!(notes[31], "console.error: late");
    assert_eq!(notes[32], "console: 6 more calls dropped");
}
