//! MutationObserver as page script uses it on JavaScriptCore: the
//! records of each kind of change, when they are delivered, transient
//! registrations, the bound on an observer's records and what an
//! observer keeps alive.

use madcawl_bindings::DomHost;
use madcawl_dom::Dom;
use madcawl_js::{Deadline, Engine, ScriptOrigin, Step};
use madcawl_js_jsc::Jsc;
use madcawl_str::DomString;

fn page() -> (Jsc, DomHost<Jsc>) {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    h.use_virtual_time();
    h.parse_document(&mut e, b"<!doctype html><body><div id=root><p id=a title=t>one</p><p id=b>two</p></div>");
    while h.run_tasks(&mut e, 100) != 0 {}
    (e, h)
}

/// `src` run as a task, then the tasks it queued; the string `out`
/// holds after.
fn run(e: &mut Jsc, h: &mut DomHost<Jsc>, src: &str) -> String {
    let url = DomString::from_wtf8(b"mo");
    let realm = h.realm;
    let src = format!("setTimeout(() => {{ {src} }});");
    let r = e.evaluate(h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    assert!(!Jsc::is_thrown(r.get()), "{src} threw");
    e.release(r);
    h.settle(e);
    while h.run_tasks(e, 100) != 0 {}
    let notes = h.take_notes();
    assert!(notes.is_empty(), "{notes:?}");
    let r = e.evaluate(h, realm, &DomString::from_wtf8(b"String(globalThis.out)"), &ScriptOrigin { url: &url, line: 1, column: 0 });
    let mut b = Vec::new();
    e.to_string(h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    h.settle(e);
    String::from_utf8(b).unwrap()
}

fn once(src: &str) -> String {
    let (mut e, mut h) = page();
    let out = run(&mut e, &mut h, src);
    h.close(&mut e);
    out
}

const SHOW: &str = "const show = (r) => [r.type, r.target.id || r.target.nodeName, r.addedNodes.length, r.removedNodes.length,
  r.previousSibling && (r.previousSibling.id || r.previousSibling.nodeName), r.nextSibling && r.nextSibling.id,
  r.attributeName, r.oldValue].join(':');";

#[test]
fn child_list_records_come_in_a_microtask_after_the_script() {
    let src = format!(
        "{SHOW} globalThis.out = []; const root = document.getElementById('root');
         queueMicrotask(() => out.push('before'));
         const mo = new MutationObserver((rs, o) => out.push(o === mo, rs.length, ...rs.map(show)));
         mo.observe(root, {{ childList: true }});
         const c = document.createElement('p'); c.id = 'c'; root.appendChild(c);
         Promise.resolve().then(() => out.push('after'));
         root.removeChild(document.getElementById('a')); document.getElementById('b').appendChild(document.createElement('i'));
         out.push('sync');"
    );
    let want = "sync,before,true,2,childList:root:1:0:b:::,childList:root:0:1::b::,after";
    assert_eq!(once(&src), want);
}

#[test]
fn attribute_records_follow_the_filter_and_keep_the_old_value() {
    let src = format!(
        "{SHOW} globalThis.out = []; const a = document.getElementById('a');
         new MutationObserver((rs) => out.push(...rs.map(show))).observe(a, {{ attributeFilter: ['title', 'lang'], attributeOldValue: true }});
         new MutationObserver((rs) => out.push('all', ...rs.map(show))).observe(a, {{ attributes: true }});
         a.title = 'u'; a.setAttribute('class', 'k'); a.removeAttribute('title'); a.lang = 'en';"
    );
    let want = "attributes:a:0:0:::title:t,attributes:a:0:0:::title:u,attributes:a:0:0:::lang:,\
                all,attributes:a:0:0:::title:,attributes:a:0:0:::class:,attributes:a:0:0:::title:,attributes:a:0:0:::lang:";
    assert_eq!(once(&src), want);
}

#[test]
fn character_data_records_have_the_old_data_and_subtree_reaches_down() {
    let src = format!(
        "{SHOW} globalThis.out = []; const t = document.getElementById('a').firstChild;
         new MutationObserver((rs) => out.push(...rs.map(show))).observe(document.body, {{ characterDataOldValue: true, subtree: true }});
         new MutationObserver((rs) => out.push('own', rs.length)).observe(document.body, {{ characterData: true }});
         t.data = 'uno'; t.appendData('!'); document.getElementById('b').firstChild.replaceData(0, 3, 'dos');"
    );
    assert_eq!(once(&src), "characterData:#text:0:0::::one,characterData:#text:0:0::::uno,characterData:#text:0:0::::two");
}

#[test]
fn a_removed_node_is_watched_until_the_next_notification() {
    let src = "globalThis.out = []; const root = document.getElementById('root'), a = document.getElementById('a');
         const mo = new MutationObserver((rs) => out.push(rs.map((r) => r.type + ':' + (r.target.id || r.target.nodeName)).join('+')));
         mo.observe(root, { attributes: true, childList: true, subtree: true });
         root.removeChild(a); a.title = 'gone'; a.firstChild.remove();
         setTimeout(() => { a.title = 'later'; out.push('tick'); });";
    assert_eq!(once(src), "childList:root+attributes:a+childList:a,tick");
}

#[test]
fn take_records_and_disconnect_empty_the_queue() {
    let src = "globalThis.out = []; const a = document.getElementById('a');
         const mo = new MutationObserver(() => out.push('called'));
         mo.observe(a, { attributes: true }); a.id = 'x'; a.id = 'y';
         const taken = mo.takeRecords(); out.push(taken.length, taken[0].attributeName, mo.takeRecords().length);
         a.id = 'z'; mo.disconnect(); a.id = 'w';
         mo.observe(a, { attributes: true }); mo.observe(a, { childList: true }); a.id = 'v';";
    assert_eq!(once(src), "2,id,0");
}

#[test]
fn bad_options_throw_a_type_error() {
    let src = "globalThis.out = []; const mo = new MutationObserver(() => {}), a = document.body;
         for (const o of [undefined, {}, { attributeOldValue: true, attributes: false }, { characterDataOldValue: true, characterData: false },
                          { attributeFilter: [], attributes: false }, { subtree: true }]) {
           try { mo.observe(a, o); out.push('ok') } catch (x) { out.push(x.name) }
         }
         for (const o of [{ attributeOldValue: false }, { attributeFilter: ['id'] }, { characterDataOldValue: false }]) { mo.observe(a, o); out.push('ok') }
         try { new MutationObserver(1) } catch (x) { out.push(x.name) }";
    assert_eq!(once(src), "TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,ok,ok,ok,TypeError");
}

#[test]
fn an_observer_keeps_at_most_its_cap_of_records() {
    let (mut e, mut h) = page();
    let src = "globalThis.out = []; const a = document.getElementById('a');
         new MutationObserver((rs) => out.push(rs.length, rs[rs.length - 1].oldValue)).observe(a, { attributeOldValue: true });
         for (let i = 0; i < 9000; i++) a.title = String(i);";
    assert_eq!(run(&mut e, &mut h, src), "8192,8190");
    assert_eq!(h.mutation_records_dropped(), 9000 - 8192);
    h.close(&mut e);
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
fn a_registration_keeps_its_observer_and_a_disconnect_lets_it_go() {
    let (mut e, mut h) = page();
    let src = "globalThis.out = []; const a = document.getElementById('a');
         new MutationObserver(() => out.push('alive')).observe(a, { attributes: true });";
    run(&mut e, &mut h, src);
    collect(&mut e, &mut h);
    let base = h.side_objects();
    assert_eq!(run(&mut e, &mut h, "document.getElementById('a').id = 'n';"), "alive");
    let src = "globalThis.mo = new MutationObserver(() => {}); mo.observe(document.body, { childList: true, subtree: true });
         for (let i = 0; i < 50; i++) document.body.appendChild(document.createElement('i')); mo.disconnect(); globalThis.mo = null;";
    run(&mut e, &mut h, src);
    collect(&mut e, &mut h);
    assert!(h.side_objects() <= base + 1, "{} side objects, {base} before", h.side_objects());
    h.close(&mut e);
}

#[test]
fn closing_the_document_with_records_queued_lets_them_go() {
    let (mut e, mut h) = page();
    let url = DomString::from_wtf8(b"mo");
    let realm = h.realm;
    let src = "new MutationObserver(() => {}).observe(document.body, { childList: true, subtree: true });
               for (let i = 0; i < 20; i++) document.body.appendChild(document.createElement('i'));";
    let r = e.evaluate(&mut h, realm, &DomString::from_wtf8(src.as_bytes()), &ScriptOrigin { url: &url, line: 1, column: 0 });
    e.release(r);
    h.close(&mut e);
}

#[test]
fn a_framework_schedules_microtasks_and_watches_its_root() {
    // the microtask trick of promise polyfills and nextTick schedulers,
    // and a renderer that builds into a container another library watches
    let src = "globalThis.out = []; let flushes = 0, counter = 0, queue = [];
         const node = document.createTextNode('');
         new MutationObserver(() => { flushes++; const q = queue; queue = []; q.forEach((f) => f()); }).observe(node, { characterData: true });
         const nextTick = (f) => { queue.push(f); node.data = String(++counter % 2); };
         const root = document.getElementById('root'); let added = 0;
         new MutationObserver((rs) => { for (const r of rs) added += [...r.addedNodes].filter((n) => n.nodeType === 1).length; })
           .observe(root, { childList: true, subtree: true });
         function render(n) {
           const f = document.createDocumentFragment();
           for (let i = 0; i < n; i++) { const li = document.createElement('li'); li.textContent = 'item ' + i; f.appendChild(li); }
           const ul = document.createElement('ul'); ul.appendChild(f); root.textContent = ''; root.appendChild(ul);
         }
         nextTick(() => out.push('t1')); nextTick(() => out.push('t2')); render(5);
         setTimeout(() => { nextTick(() => out.push('t3:' + added)); render(3); });
         setTimeout(() => out.push('flushes ' + flushes + ' added ' + added), 10);";
    assert_eq!(once(src), "t1,t2,t3:1,flushes 2 added 2");
}

#[test]
fn one_operation_at_a_parent_is_one_record_of_all_its_nodes() {
    let (mut e, mut h) = page();
    let src = "globalThis.out = []; const root = document.getElementById('root'), a = document.getElementById('a');
         const mo = new MutationObserver(() => {}); mo.observe(root, { childList: true });
         root.innerHTML = '<p>r</p>'.repeat(10000);
         const rows = [...root.childNodes]; root.textContent = '';
         const [fill, empty, ...rest] = mo.takeRecords();
         const same = (list, nodes) => list.length === nodes.length && nodes.every((n, i) => list[i] === n);
         out.push(rest.length, fill.removedNodes[0] === a, fill.removedNodes.length, same(fill.addedNodes, rows), same(empty.removedNodes, rows),
                  empty.addedNodes.length, fill.previousSibling, fill.nextSibling);";
    assert_eq!(run(&mut e, &mut h, src), "0,true,2,true,true,0,,");
    assert_eq!(h.mutation_records_dropped(), 0);
    h.close(&mut e);
}

#[test]
fn a_fragment_insertion_and_an_append_are_one_record_and_a_move_two() {
    let src = format!(
        "{SHOW} globalThis.out = []; const root = document.getElementById('root'), b = document.getElementById('b');
         const f = document.createDocumentFragment(); for (const id of ['x', 'y']) {{ const p = document.createElement('p'); p.id = id; f.appendChild(p); }}
         const mo = new MutationObserver((rs) => out.push(...rs.map(show))); mo.observe(root, {{ childList: true }}); mo.observe(f, {{ childList: true }});
         root.insertBefore(f, b);
         const z = document.createElement('p'); z.id = 'z'; root.append(z, 'text');
         root.insertBefore(z, b);"
    );
    let want = "childList:#document-fragment:0:2::::,childList:root:2:0:a:b::,childList:root:2:0:b:::,\
                childList:root:0:1:b:::,childList:root:1:0:y:b::";
    assert_eq!(once(&src), want);
}

#[test]
fn observers_are_notified_in_the_order_they_were_made() {
    let src = "globalThis.out = []; const a = document.getElementById('a'), b = document.getElementById('b');
         const first = new MutationObserver(() => out.push('first')), second = new MutationObserver(() => out.push('second'));
         first.observe(a, { attributes: true }); second.observe(b, { attributes: true });
         b.title = 'x'; a.title = 'y';";
    assert_eq!(once(src), "first,second");
}

#[test]
fn records_of_what_the_parser_inserted_come_before_the_jobs_of_its_next_script() {
    let mut e = Jsc::new();
    let mut h = DomHost::new(&mut e, Dom::new());
    h.install_window(&mut e);
    h.use_virtual_time();
    let page = "<!doctype html><body><script>globalThis.out = [];
        new MutationObserver((rs) => out.push('records')).observe(document.body, { childList: true, subtree: true });
        document.write('<p>w</p><script>Promise.resolve().then(() => out.push(\\'job\\'))<\\/script>');
        </script>";
    h.parse_document(&mut e, page.as_bytes());
    while h.run_tasks(&mut e, 100) != 0 {}
    let (url, realm) = (DomString::from_wtf8(b"mo"), h.realm);
    let r = e.evaluate(&mut h, realm, &DomString::from_wtf8(b"String(out)"), &ScriptOrigin { url: &url, line: 1, column: 0 });
    let mut b = Vec::new();
    e.to_string(&mut h, r.get()).expect("a string").write_wtf8(&mut b);
    e.release(r);
    assert_eq!(String::from_utf8(b).unwrap(), "records,job");
    assert!(h.take_notes().is_empty());
    h.close(&mut e);
}

#[test]
fn a_detached_observed_node_and_its_observer_are_collected() {
    let (mut e, mut h) = page();
    collect(&mut e, &mut h);
    let (nodes, sides) = (h.dom.node_count(), h.side_objects());
    let src = "for (let i = 0; i < 50; i++) {
           const d = document.createElement('div'); d.appendChild(document.createElement('i'));
           const mo = new MutationObserver(() => d.title + mo); mo.observe(d, { attributes: true, subtree: true }); d.firstChild.title = 'x';
         }
         globalThis.out = 'ok';";
    assert_eq!(run(&mut e, &mut h, src), "ok");
    collect(&mut e, &mut h);
    collect(&mut e, &mut h);
    assert!(h.dom.node_count() <= nodes + 2, "{} nodes, {nodes} before", h.dom.node_count());
    assert!(h.side_objects() <= sides + 2, "{} side objects, {sides} before", h.side_objects());
    h.close(&mut e);
}
