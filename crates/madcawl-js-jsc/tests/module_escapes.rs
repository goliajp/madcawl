//! Module bodies that try to run outside the function they are compiled
//! into, line separators and hashbangs, and where a module's errors are
//! reported.

mod module_page;

use module_page::Page;

/// The escape fixtures, each the body of a module of that name.
const ESCAPES: [(&str, &str); 5] = [
    ("function_division.js", include_str!("module_escapes/function_division.js")),
    ("for_of.js", include_str!("module_escapes/for_of.js")),
    ("prefix_increment.js", include_str!("module_escapes/prefix_increment.js")),
    ("await_name.js", include_str!("module_escapes/await_name.js")),
    ("nbsp.js", include_str!("module_escapes/nbsp.js")),
];

/// `p` ran no fixture outside its module, and reported five syntax errors.
fn assert_no_escape(p: &mut Page) {
    assert_eq!(p.eval("typeof hit"), "undefined");
    let errors = p.errors();
    assert_eq!(errors.len(), 5, "{errors:?}");
    for x in errors {
        assert!(x.message.starts_with("SyntaxError"), "{x:?}");
    }
}

fn escape_scripts() -> String {
    ESCAPES.iter().map(|(n, _)| format!("<script type=module src={n}></script>")).collect()
}

#[test]
fn separators_end_line_comments_and_a_hashbang_line_is_allowed() {
    let html = "<script type=module src=ls.js></script><script type=module src=escape.js id=escape></script>
<script type=module src=bang.js></script>";
    let files = [
        ("ls.js", "// c\u{2028}import('./d.js').then(ns => log.push('d:' + ns.v)) <!-- c\u{2029}log.push('ls')"),
        ("d.js", "export const v = 1;"),
        ("escape.js", "// c\u{2028}}})();log.push('escaped');(function*(){"),
        ("bang.js", "#!/usr/bin/env node\nlog.push('bang')"),
    ];
    let mut p = Page::new(html, &files);
    assert_eq!(p.log(), "ls bang d:1");
    assert_eq!(p.h.reported, 1, "the escape attempt is a syntax error");
    p.close();
}

/// Each fixture is a body our lexer reads otherwise than the engine
/// (division or regular expression, white space or name), shaped to
/// close the generator function the module is compiled into and run
/// `globalThis.hit = n` outside it.
#[test]
fn a_body_the_lexer_misreads_never_runs_outside_its_module() {
    let mut p = Page::new(&escape_scripts(), &ESCAPES);
    assert_no_escape(&mut p);
    p.close();
}

/// The loader keeps the built-ins it was made with, before any page
/// script ran: a classic script that replaces them neither stops modules
/// running nor lets a fixture skip the check of its body.
#[test]
fn built_ins_a_classic_script_replaces_do_not_reach_the_module_loader() {
    let tamper = "<script>
const real = Object.getPrototypeOf;
Object.getPrototypeOf = o => {
  const p = real(o);
  return p && p.constructor && p.constructor.name === 'GeneratorFunction' ? { prototype: p.prototype, constructor: function () {} } : p;
};
Reflect.apply = () => {};
SyntaxError = function () {};
</script>";
    let mut files = ESCAPES.to_vec();
    files.push(("ok.js", "import { v } from './v.js'; log.push('ok:' + v)"));
    files.push(("v.js", "export const v = 1;"));
    let html = format!("{tamper}{}<script type=module src=ok.js></script>", escape_scripts());
    let mut p = Page::new(&html, &files);
    assert_no_escape(&mut p);
    assert_eq!(p.log(), "ok:1");
    p.close();
}

/// A syntax error is found compiling the body on its own, where the
/// engine knows the line but not the column.
#[test]
fn errors_name_the_module_and_its_line() {
    let html = "<script type=module src=syntax.js></script><script type=module src=throws.js></script>";
    let files = [("syntax.js", "let a = 1;\n\nlet a = 2;\n"), ("throws.js", "import './syntax2.js';\n"), ("syntax2.js", "export let b = 1;\n  null.x;\n")];
    let mut p = Page::new(html, &files);
    let got: Vec<(String, u32, u32)> = p.errors().into_iter().map(|x| (x.source, x.line, x.column)).collect();
    assert_eq!(got, [("https://a.test/dir/syntax.js".to_owned(), 3, 0), ("https://a.test/dir/syntax2.js".to_owned(), 2, 7)]);
    p.close();
}
