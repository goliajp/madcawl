//! Module scripts on JavaScriptCore, their graphs fetched through the
//! embedder as the network service would answer: the order and
//! once-per-URL running of module scripts, static imports and exports,
//! `import()`, cycles, CORS, failed fetches, `nomodule`, and a page
//! shaped like a bundler's build of a sign-in form.

mod module_page;

use module_page::Page;

#[test]
fn module_scripts_run_after_parsing_in_document_order_once_per_url() {
    let html = "<script>log.push('classic1')</script>
<script type=module>import { v } from './a.js'; log.push('inline:' + v + ':' + (document.currentScript === null))</script>
<script type=module src=b.js></script><script type=module src=./b.js></script><script defer src=c.js></script>
<script>log.push('classic2'); for (const s of document.querySelectorAll('script[src]')) s.addEventListener('load', () => log.push('load:' + s.getAttribute('src')))</script>";
    let files = [
        ("a.js", "log.push('a'); export const v = 1;"),
        ("b.js", "log.push('b:' + (this === undefined)); try { undeclared = 1 } catch (x) { log.push('strict:' + x.name) }"),
        ("c.js", "log.push('c')"),
    ];
    let mut p = Page::new(html, &files);
    assert_eq!(p.log(), "classic1 classic2 a inline:1:true b:true strict:ReferenceError load:b.js load:./b.js c load:c.js");
    assert_eq!(p.asked, ["https://a.test/dir/a.js", "https://a.test/dir/b.js"]);
    assert_eq!(p.eval("document.readyState"), "complete");
    p.close();
}

#[test]
fn static_imports_bind_names_defaults_namespaces_and_re_exports_live() {
    let html = "<script type=module>
import def, { count, inc, label as l } from './counter.js';
import * as ns from './counter.js';
import { inc as again, fromStar, all, renamed } from './hub.js';
inc(); again();
log.push(count, ns.count, def(), l, fromStar, all.label, renamed, Object.keys(ns).join(','), String(ns[Symbol.toStringTag]));
try { count = 5 } catch (x) { log.push(x.name) }
log.push(import.meta.url);
</script>";
    let files = [
        ("counter.js", "export let count = 0; export function inc() { count++ } export const label = 'L'; export default function () { return 'd' + count }"),
        ("hub.js", "export * from './counter.js'; export * from './star.js'; export * as all from './counter.js'; export { label as renamed } from './counter.js';"),
        ("star.js", "export const fromStar = 's'; export default 'not re-exported';"),
    ];
    let mut p = Page::new(html, &files);
    assert_eq!(p.log(), "2 2 d2 L s L L count,default,inc,label Module TypeError https://a.test/dir/page");
    assert_eq!(p.asked.len(), 3, "each module fetched once");
    p.close();
}

#[test]
fn import_returns_a_promise_of_the_namespace_and_rejects_when_it_fails() {
    let html = "<script type=module>
import('./d.js').then(ns => log.push('d:' + ns.default + ':' + ns.n));
Promise.all([import('./d.js'), import('./sub/../d.js')]).then(([a, b]) => log.push('same:' + (a === b)));
import('./missing.js').catch(x => log.push('missing:' + x.name));
import('bare').catch(x => log.push('bare:' + x.name));
import('./throws.js').catch(x => log.push('threw:' + x.message));
log.push('sync');
</script>";
    let files = [("d.js", "log.push('d runs'); export default 'D'; export const n = 1;"), ("throws.js", "throw new Error('boom')")];
    let mut p = Page::new(html, &files);
    assert_eq!(p.log(), "sync bare:TypeError d runs d:D:1 same:true missing:TypeError threw:boom");
    p.close();
}

#[test]
fn a_cycle_runs_each_module_once_with_hoisted_functions_and_the_dead_zone() {
    let html = "<script type=module src=a.js></script>";
    let files = [
        ("a.js", "import { b } from './b.js'; export function fa() { return 'fa' } export let late = 1; log.push('a:' + b())"),
        ("b.js", "import { fa, late } from './a.js'; export function b() { return 'b+' + fa() + late }
try { late } catch (x) { log.push('tdz:' + x.name) } log.push('b:' + fa())"),
    ];
    let mut p = Page::new(html, &files);
    assert_eq!(p.log(), "tdz:ReferenceError b:fa a:b+fa1");
    p.close();
}

#[test]
fn modules_of_another_origin_need_cors_and_a_failed_fetch_fires_error() {
    let html = "<script type=module src='https://cdn.test/cors-ok.js'></script>
<script type=module src='https://cdn.test/closed.js' id=closed></script>
<script type=module id=deep>import './missing.js'; log.push('never')</script>
<script type=module src=plain.js id=plain></script>
<script type=module id=syntax>import './bad.js'; log.push('never')</script>
<script>for (const s of document.querySelectorAll('script[id]')) s.addEventListener('error', () => log.push('error:' + s.id))</script>";
    let files = [
        ("https://cdn.test/cors-ok.js", "import './cors-ok2.js'; log.push('cdn')"),
        ("https://cdn.test/cors-ok2.js", "log.push('cdn2')"),
        ("https://cdn.test/closed.js", "log.push('never')"),
        ("bad.js", "export {"),
        ("plain.js", "log.push('never')"),
    ];
    let mut p = Page::new(html, &files);
    assert_eq!(p.log(), "cdn2 cdn error:closed error:deep error:plain");
    assert_eq!(p.h.reported, 1, "the syntax error is reported, with no error event");
    p.close();
}

#[test]
fn an_entry_importing_300_modules_runs() {
    let names: Vec<String> = (0..300).map(|i| format!("m{i}.js")).collect();
    let bodies: Vec<String> = (0..300).map(|i| format!("export const v = {i};")).collect();
    let imports: String = (0..300).map(|i| format!("import {{ v as v{i} }} from './m{i}.js';\n")).collect();
    let sum: String = (0..300).map(|i| format!("v{i}")).collect::<Vec<_>>().join("+");
    let entry = format!("{imports}log.push('sum:' + ({sum}));");
    let mut files: Vec<(&str, &str)> = names.iter().map(String::as_str).zip(bodies.iter().map(String::as_str)).collect();
    files.push(("entry.js", &entry));
    let mut p = Page::new("<script type=module src=entry.js></script>", &files);
    assert_eq!(p.log(), "sum:44850");
    assert_eq!(p.asked.len(), 301);
    assert_eq!(p.h.fetches_in_flight(), 0);
    p.close();
}

#[test]
fn imports_are_read_only_anonymous_defaults_are_named_default_and_import_methods_stay() {
    let html = "<script type=module>
import { v } from './v.js'; import d from './fn.js'; import k from './cls.js'; import a from './arrow.js'; import g from './named.js';
try { v = 2 } catch (x) { log.push(x.name) }
log.push(v, d.name, k.name, a.name, g.name);
class C { import(x) { return 'm' + x } static import() { return 's' } }
const o = { async import() { return 1 }, import(x) { return 'o' + x } };
log.push(new C().import(1), C.import(), o.import(2), o.return / 2 / 1);
</script>";
    let files = [
        ("v.js", "export const v = 1;"),
        ("fn.js", "export default function () {}"),
        ("cls.js", "export default class {}"),
        ("arrow.js", "export default () => {}"),
        ("named.js", "export default function g() {}"),
    ];
    let mut p = Page::new(html, &files);
    assert_eq!(p.log(), "TypeError 1 default default default g m1 s o2 NaN");
    p.close();
}

#[test]
fn nomodule_classic_scripts_are_skipped_and_script_inserted_modules_run() {
    let html = "<body><script nomodule>log.push('old')</script><script type=module nomodule>log.push('module')</script>
<script>const s = document.createElement('script'); s.type = 'module'; s.src = 'late.js'; document.body.appendChild(s); log.push('new')</script>";
    let mut p = Page::new(html, &[("late.js", "log.push('late')")]);
    assert_eq!(p.log(), "new module late");
    p.close();
}

#[test]
fn import_in_a_classic_script_is_left_to_the_engine() {
    let mut p = Page::new("<script>import('./d.js').then(() => log.push('ran'), x => log.push('rejected:' + x.name))</script>", &[("d.js", "")]);
    assert_eq!(p.log(), "rejected:Error");
    assert!(p.asked.is_empty());
    p.close();
}

#[test]
fn a_bundler_shaped_sign_in_page_renders_its_form() {
    let html = r#"<!doctype html><html><head><script type="module" crossorigin src="/assets/index-Dx1.js"></script></head><body><div id="root"></div></body></html>"#;
    let index = "import{r as e,c as t,j as n}from\"./vendor-Ab2.js\";const s=(o,i)=>o().then(a=>(i&&n(i),a));
let r=document.getElementById(\"root\");e(r,\"main\");s(()=>import(\"./SignIn-Cd3.js\"),new URL(\"./x.css\",import.meta.url).href).then(o=>o.default(r,t()))";
    let vendor = "let o=0;const l=[];function c(){return o}function r(i,a){o++;const d=document.createElement(a);return i.appendChild(d),d}
function j(i){l.push(i)}export{r,c,j,l as styles}";
    let sign_in = "import{r as e,styles as y}from\"./vendor-Ab2.js\";export default function(t,n){const f=e(t.firstChild,\"form\");
const i=e(f,\"input\");i.type=\"email\";i.name=\"email\";i.placeholder=\"Enter your email\";const b=e(f,\"button\");
b.textContent=\"Continue with email\";log.push(\"made \"+n+\" \"+y.length)}";
    let files = [("https://a.test/assets/index-Dx1.js", index), ("https://a.test/assets/vendor-Ab2.js", vendor), ("https://a.test/assets/SignIn-Cd3.js", sign_in)];
    let mut p = Page::new(html, &files);
    assert_eq!(p.log(), "made 1 1");
    let form = "const f = document.querySelector('#root > main > form'); [f.children.length, f.querySelector('input').type, f.querySelector('input').name, f.querySelector('button').textContent].join('|')";
    assert_eq!(p.eval(form), "2|email|email|Continue with email");
    assert_eq!(p.asked.len(), 3);
    p.close();
}
