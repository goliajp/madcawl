use super::{Inside, Kind, MAX_DEPTH, lex, text};

fn kinds(src: &str) -> Vec<(Kind, &str)> {
    lex(src).unwrap().iter().map(|t| (t.kind, text(src, t))).collect()
}

#[test]
fn regex_and_division_are_told_apart_by_the_token_before() {
    let k = kinds("a = b / c / d; if (x) /re/g.test(y); x = {} / 2; {} /r/; f(/\\//, `t${ {a: 1} }u`)");
    let regexes: Vec<&str> = k.iter().filter(|t| t.0 == Kind::Regex).map(|t| t.1).collect();
    assert_eq!(regexes, ["/re/g", "/r/", "/\\//"]);
    assert!(k.contains(&(Kind::TemplateHead, "`t${")) && k.contains(&(Kind::Template, "}u`")));
}

#[test]
fn comments_strings_and_templates_hide_what_is_in_them() {
    let k = kinds("// import('a')\n'import(\"b\")' /* import */ `${`import(`}` import.meta");
    let names: Vec<&str> = k.iter().filter(|t| t.0 == Kind::Name).map(|t| t.1).collect();
    assert_eq!(names, ["import", "meta"]);
    assert!(lex("a\n/* x\n*/ b").unwrap()[1].nl);
}

#[test]
fn depth_counts_open_brackets_and_closers_get_their_openers() {
    let toks = lex("f({ a: [1] }) // x").unwrap();
    let depths: Vec<u16> = toks.iter().map(|t| t.depth).collect();
    assert_eq!(depths, [0, 0, 1, 2, 2, 2, 3, 2, 1, 0]);
}

#[test]
fn what_does_not_tokenize_is_an_error() {
    for src in ["'abc", "`a${b", "/* x", "f(]", "a }", "/re\n/"] {
        assert!(lex(src).is_err(), "{src}");
    }
    assert_eq!(kinds("1e-5 0x1e+5 .5n")[..3], [(Kind::Num, "1e-5"), (Kind::Num, "0x1e"), (Kind::Punct, "+")]);
}

#[test]
fn keywords_after_a_dot_are_property_names() {
    let k = kinds("a = o.return / 2 / 3; o.for(x) / 2 / 1; arr.with(a) / 4 / 5; o?.if(1) / 2 / 3; export default /re/g");
    let regexes: Vec<&str> = k.iter().filter(|t| t.0 == Kind::Regex).map(|t| t.1).collect();
    assert_eq!(regexes, ["/re/g"]);
}

#[test]
fn html_like_comments_are_comments_as_in_a_classic_script() {
    let k = kinds("a <!-- 'x\nb\n--> 'y\nc --> d");
    let names: Vec<&str> = k.iter().filter(|t| t.0 == Kind::Name).map(|t| t.1).collect();
    assert_eq!(names, ["a", "b", "c", "d"]);
    assert!(k.contains(&(Kind::Punct, "--")));
}

#[test]
fn class_bodies_and_object_literals_are_told_apart_from_blocks() {
    let src = "class A extends B { m() {} } x = class { n() {} }; ({ a: 1 }); { b } o.class; { c }";
    let toks = lex(src).unwrap();
    let inside = |name: &str| toks.iter().find(|t| text(src, t) == name).unwrap().inside;
    let got = ["m", "n", "a", "b", "c"].map(inside);
    assert_eq!(got, [Inside::Class, Inside::Class, Inside::Object, Inside::Other, Inside::Other]);
}

#[test]
fn brackets_nested_too_deeply_are_refused() {
    assert_eq!(lex(&"[".repeat(MAX_DEPTH + 1)).unwrap_err().0, MAX_DEPTH);
    assert!(lex(&"`${".repeat(MAX_DEPTH + 1)).is_err());
    let ok = format!("{}{}", "(".repeat(MAX_DEPTH), ")".repeat(MAX_DEPTH));
    assert!(lex(&ok).is_ok());
}

#[test]
fn line_and_paragraph_separators_end_line_comments_as_in_the_engine() {
    let k = kinds("// a\u{2028}b <!-- c\u{2029}d\u{2028}--> e\u{2029}f");
    let names: Vec<&str> = k.iter().filter(|t| t.0 == Kind::Name).map(|t| t.1).collect();
    assert_eq!(names, ["b", "d", "f"]);
    assert!(lex("// x\u{2028}}})();").is_err(), "a closer after the separator is seen");
    let toks = lex("#!/usr/bin/env node\u{2028}x").unwrap();
    assert!(toks.len() == 1 && toks[0].nl);
}

#[test]
fn space_separators_and_the_byte_order_mark_are_white_space_and_end_names() {
    for sp in ['\u{a0}', '\u{1680}', '\u{2000}', '\u{200a}', '\u{202f}', '\u{205f}', '\u{3000}', '\u{feff}'] {
        let src = format!("{sp}typeof{sp}/'/{sp}+ a{sp}b");
        let k = kinds(&src);
        assert_eq!(k, [(Kind::Name, "typeof"), (Kind::Regex, "/'/"), (Kind::Punct, "+"), (Kind::Name, "a"), (Kind::Name, "b")], "U+{:04X}", u32::from(sp));
    }
    assert_eq!(kinds("caf\u{e9} \u{3b1}\u{3b2}"), [(Kind::Name, "caf\u{e9}"), (Kind::Name, "\u{3b1}\u{3b2}")]);
}
