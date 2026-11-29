use super::{Anonymous, Export, ImportName, parse};
use crate::module_lower::{lower, unquote};

#[test]
fn imports_and_exports_are_read_and_taken_out_keeping_the_lines() {
    let src = "import d, { a, b as c, \"s\" as e } from './x.js';\nimport * as ns from \"./y.js\"\nimport './z.js';
export const k = 1, { m, n: [o] } = obj;\nexport function f() { return import('./w.js').then(() => import.meta.url) }
export { k as kk, d as dd, ns as nn };\nexport * from './x.js'; export * as all from './y.js';\nexport { q as r } from './q.js'
export default class {}\n";
    let p = parse(src).unwrap();
    assert_eq!(p.requests, ["./x.js", "./y.js", "./z.js", "./q.js"].map(String::from));
    let imports: Vec<(&str, usize, &ImportName)> = p.imports.iter().map(|i| (i.local.as_str(), i.req, &i.name)).collect();
    let named = |s: &str| ImportName::Named(s.to_owned());
    assert_eq!(
        imports,
        [("d", 0, &named("default")), ("a", 0, &named("a")), ("c", 0, &named("b")), ("e", 0, &named("s")), ("ns", 1, &ImportName::Namespace)]
    );
    let exports: Vec<(&str, &Export)> = p.exports.iter().map(|(n, e)| (n.as_str(), e)).collect();
    assert_eq!(
        exports,
        [
            ("k", &Export::Local(0)),
            ("m", &Export::Local(1)),
            ("o", &Export::Local(2)),
            ("f", &Export::Local(3)),
            ("kk", &Export::Local(0)),
            ("dd", &Export::Indirect(0, named("default"))),
            ("nn", &Export::Indirect(1, ImportName::Namespace)),
            ("all", &Export::Indirect(1, ImportName::Namespace)),
            ("r", &Export::Indirect(3, named("q"))),
            ("default", &Export::Local(4)),
        ]
    );
    assert_eq!(p.stars, [0]);
    let names: Vec<&str> = p.locals.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["k", "m", "o", "f", "__madcawl_d"]);
    assert_eq!(src.lines().count(), p.body.lines().count());
    assert!(p.body.contains(" const k = 1") && p.body.contains("__madcawl_m.i('./w.js')") && p.body.contains("=> __madcawl_m.meta.url"));
    assert!(p.body.contains(" class __madcawl_d {}") && !p.body.contains("import ") && !p.body.contains("export"));
}

#[test]
fn a_default_expression_declares_a_constant_and_a_named_function_keeps_its_name() {
    let p = parse("export default 1 + 2\n").unwrap();
    assert_eq!(p.body, "const __madcawl_d = 1 + 2\n");
    let p = parse("export default async function g() {}").unwrap();
    assert_eq!((p.body.as_str(), p.locals[0].0.as_str()), (" async function g() {}", "g"));
    let p = parse("export default function* () {}").unwrap();
    assert_eq!(p.body, " function* __madcawl_d () {}");
}

#[test]
fn reassigned_exports_are_marked_so_they_are_read_live() {
    let p = parse("export let n = 0; export const c = 1; export function inc() { n++ }\nlet s; export { s }; s = 2").unwrap();
    let marks: Vec<(&str, bool)> = p.locals.iter().map(|(n, m)| (n.as_str(), *m)).collect();
    assert_eq!(marks, [("n", true), ("c", false), ("inc", false), ("s", true)]);
}

#[test]
fn what_is_not_a_module_is_refused() {
    for src in ["import { a from './x.js'", "export { a, a }", "export foo", "import j from './a.json' with { type: 'json' }", "f(}"] {
        assert!(parse(src).is_err(), "{src}");
    }
    assert!(parse("o.import(1); o.export = 2; ({ import: 1, export: 2 })").is_ok_and(|p| p.requests.is_empty() && p.exports.is_empty()));
}

#[test]
fn lowering_declares_the_imports_or_reads_them_through_a_with_object() {
    let p = parse("import { a } from './a.js'; export const b = a;").unwrap();
    let fast = lower(&p, false);
    assert!(fast.body.starts_with("\"use strict\";let a;__madcawl_m.l([()=>b],[__madcawl_v=>{a=__madcawl_v}]);yield;"), "{}", fast.body);
    assert_eq!(fast.script, format!("(function*(__madcawl_m){{{}}})", fast.body));
    let live = lower(&p, true);
    assert!(live.body.starts_with("\"use strict\";__madcawl_m.l([()=>b],null);yield;"), "{}", live.body);
    assert_eq!(live.script, format!("(function(__madcawl_w){{with(__madcawl_w)return function*(__madcawl_m){{{}}}}})", live.body));
    assert!(live.body.ends_with('\n'));
}

#[test]
fn import_naming_a_method_is_no_call() {
    let src = "class A { import(x) {} static import() {} async import() {} }\nconst o = { async import() {}, get import() {}, import(y) {} };
import('./a.js'); { import('./b.js') } f(import('./c.js')); switch (x) { case 1: { import('./d.js') } }";
    let p = parse(src).unwrap();
    assert_eq!(p.body.matches("__madcawl_m.i(").count(), 4, "{}", p.body);
}

#[test]
fn local_bindings_take_identifiers_and_names_take_strings_where_allowed() {
    let refused = ["import { \"a\" } from './x.js'", "import { a as \"b\" } from './x.js'", "import * as \"n\" from './x.js'", "export { \"a\" }", "let a; export { \"a\" as b }"];
    for src in refused {
        assert!(parse(src).is_err(), "{src}");
    }
    let p = parse("import { \"a-b\" as c } from './x.js'; export { c as \"c d\" }; export { \"e f\" as \"g\" } from './y.js'; export * as \"h\" from './z.js'").unwrap();
    assert_eq!((p.imports[0].local.as_str(), &p.imports[0].name), ("c", &ImportName::Named("a-b".to_owned())));
    let exports: Vec<(&str, &Export)> = p.exports.iter().map(|(n, e)| (n.as_str(), e)).collect();
    let named = |s: &str| ImportName::Named(s.to_owned());
    assert_eq!(exports, [("c d", &Export::Indirect(0, named("a-b"))), ("g", &Export::Indirect(1, named("e f"))), ("h", &Export::Indirect(2, ImportName::Namespace))]);
}

#[test]
fn string_escapes_are_decoded() {
    let cases = [
        (r#""a\u{1F600}b""#, "a\u{1F600}b"),
        (r#"'\x41\r\0\b\f\v'"#, "A\r\0\u{8}\u{c}\u{b}"),
        (r#""😀\uD800""#, "\u{1F600}\u{fffd}"),
        ("'a\\\r\nb\\\nc'", "abc"),
    ];
    for (lit, want) in cases {
        assert_eq!(unquote(lit), want, "{lit}");
    }
}

#[test]
fn a_default_with_no_name_and_assigned_imports_are_marked() {
    let marks = |src: &str| parse(src).map(|p| (p.anonymous_default, p.assigns_import)).unwrap();
    assert_eq!(marks("export default function () {}"), (Some(Anonymous::Hoisted), false));
    assert_eq!(marks("export default class {}"), (Some(Anonymous::Late), false));
    assert_eq!(marks("export default () => {}"), (Some(Anonymous::Late), false));
    assert_eq!(marks("export default class K {}"), (None, false));
    assert_eq!(marks("import { a } from './a.js'; (a) = 1"), (None, true));
    assert_eq!(marks("import { a } from './a.js'; f(a)"), (None, false));
}

#[test]
fn binding_patterns_nested_too_deeply_are_refused() {
    let src = format!("export let {}x{} = [];", "[".repeat(300), "]".repeat(300));
    assert!(parse(&src).is_err_and(|e| e.contains("nested too deeply")), "{src}");
}

#[test]
fn a_hashbang_line_is_emptied_keeping_its_line_break() {
    let p = parse("#!/usr/bin/env node\nexport const a = 1;").unwrap();
    assert_eq!(p.body, "\n const a = 1;");
    let p = parse("// c\u{2028}import('./a.js')").unwrap();
    assert_eq!(p.body, "// c\u{2028}__madcawl_m.i('./a.js')");
}
