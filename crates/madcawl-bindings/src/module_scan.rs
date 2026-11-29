//! Where a module's names are declared and where they may be assigned,
//! read off its tokens (`module_lex.rs`) without scopes: a name counts
//! as assigned when any occurrence of it is an assignment target, its
//! shadows' included. So the answer errs only one way, which costs speed
//! and never correctness (`modules.rs` reads such a binding live). A
//! parenthesized target (`(x) = v`, `((x))++`) counts; an assignment in
//! text given to a direct `eval` is not seen.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};

use crate::module_lex::{Kind, Tok, text};

pub(crate) struct Toks<'a> {
    pub src: &'a str,
    pub t: &'a [Tok],
    /// A binding pattern was nested past [`MAX_NESTING`].
    pub too_deep: Cell<bool>,
}

/// Binding patterns nested in one another that are read.
const MAX_NESTING: u32 = 256;

const ASSIGN: [&str; 16] = ["=", "+=", "-=", "*=", "/=", "%=", "**=", "<<=", ">>=", ">>>=", "&=", "|=", "^=", "&&=", "||=", "??="];

impl<'a> Toks<'a> {
    pub(crate) fn new(src: &'a str, t: &'a [Tok]) -> Self {
        Toks { src, t, too_deep: Cell::new(false) }
    }

    pub(crate) fn is(&self, k: usize, s: &str) -> bool {
        self.t.get(k).is_some_and(|t| matches!(t.kind, Kind::Name | Kind::Punct) && text(self.src, t) == s)
    }

    pub(crate) fn kind(&self, k: usize) -> Option<Kind> {
        self.t.get(k).map(|t| t.kind)
    }

    pub(crate) fn str(&self, k: usize) -> &'a str {
        text(self.src, &self.t[k])
    }

    /// Whether token `k` is a property name after `.` or `?.`.
    pub(crate) fn after_dot(&self, k: usize) -> bool {
        k > 0 && (self.is(k - 1, ".") || self.is(k - 1, "?."))
    }

    fn closes(&self, k: usize, depth: u16) -> bool {
        self.t.get(k).is_none_or(|t| t.depth < depth || (t.depth == depth && matches!(self.str(k), "]" | "}" | ")")))
    }

    /// Past the tokens from `k` up to a `,` at `depth`, or the end of
    /// the brackets `depth` is inside.
    fn skip_to(&self, mut k: usize, depth: u16) -> usize {
        while k < self.t.len() && self.t[k].depth >= depth && !(self.t[k].depth == depth && self.is(k, ",")) {
            k += 1;
        }
        k
    }

    /// The names the binding pattern at `k` declares, pushed as token
    /// indices; the token after it (`k` itself when there is none).
    pub(crate) fn pattern(&self, k: usize, out: &mut Vec<usize>) -> usize {
        self.nested(k, out, 0)
    }

    fn nested(&self, k: usize, out: &mut Vec<usize>, level: u32) -> usize {
        if level > MAX_NESTING {
            self.too_deep.set(true);
            return k;
        }
        match self.t.get(k) {
            Some(t) if t.kind == Kind::Name => {
                out.push(k);
                k + 1
            }
            Some(t) if self.is(k, "[") || self.is(k, "{") => {
                let (d, object) = (t.depth, self.is(k, "{"));
                let mut j = k + 1;
                while !self.closes(j, d) {
                    let from = j;
                    if self.is(j, ",") {
                        j += 1;
                        continue;
                    }
                    if self.is(j, "...") {
                        j = self.nested(j + 1, out, level + 1);
                    } else if object {
                        j = self.property(j, d, out, level + 1);
                    } else {
                        j = self.nested(j, out, level + 1);
                    }
                    if self.is(j, "=") {
                        j = self.skip_to(j + 1, d + 1);
                    }
                    if j == from {
                        j = self.skip_to(j + 1, d + 1);
                    }
                }
                j + 1
            }
            _ => k,
        }
    }

    fn property(&self, j: usize, d: u16, out: &mut Vec<usize>, level: u32) -> usize {
        if self.is(j, "[") {
            let k = self.skip_to(j + 1, d + 2);
            return if self.is(k + 1, ":") { self.nested(k + 2, out, level) } else { k + 1 };
        }
        if self.is(j + 1, ":") {
            return self.nested(j + 2, out, level);
        }
        if self.kind(j) == Some(Kind::Name) {
            out.push(j);
        }
        j + 1
    }

    /// The names a declaration list from `k` (after `let`, `var` or
    /// `const`) declares; the token that ends it.
    pub(crate) fn declarators(&self, mut k: usize, out: &mut Vec<usize>) -> usize {
        let Some(base) = self.t.get(k).map(|t| t.depth) else { return k };
        loop {
            let next = self.pattern(k, out);
            if next == k {
                return k;
            }
            k = next;
            if self.is(k, "=") {
                k = self.initializer(k + 1, base);
            }
            if !self.is(k, ",") || self.t[k].depth != base {
                return k;
            }
            k += 1;
        }
    }

    /// Past an initializer from `k`: up to a `,` or `;` at `base`, the end
    /// of the brackets around it, or a line break where a statement ends.
    fn initializer(&self, mut k: usize, base: u16) -> usize {
        let start = k;
        while let Some(t) = self.t.get(k) {
            if t.depth < base || (t.depth == base && (self.is(k, ",") || self.is(k, ";"))) {
                break;
            }
            if t.depth == base && t.nl && k > start && self.ends_operand(k - 1) && self.starts_operand(k) {
                break;
            }
            k += 1;
        }
        k
    }

    fn ends_operand(&self, k: usize) -> bool {
        match self.t[k].kind {
            Kind::Punct => matches!(self.str(k), ")" | "]" | "}" | "++" | "--"),
            Kind::Name => !matches!(self.str(k), "in" | "of" | "typeof" | "instanceof" | "new" | "delete" | "void" | "return" | "await" | "yield"),
            Kind::TemplateHead => false,
            _ => true,
        }
    }

    fn starts_operand(&self, k: usize) -> bool {
        self.t[k].kind != Kind::Punct || self.is(k, "{")
    }
}

/// For each of `names`, whether it may be given another value after
/// its declaration: it is not a top-level `const`, and some occurrence
/// of it is an assignment target.
pub(crate) fn mutable(p: &Toks<'_>, names: &[&str]) -> Vec<bool> {
    let n = p.t.len();
    let mut declared = vec![false; n];
    let mut consts = HashSet::new();
    let mut found = Vec::new();
    for k in 0..n {
        if p.kind(k) != Some(Kind::Name) || p.after_dot(k) {
            continue;
        }
        found.clear();
        match p.str(k) {
            "let" | "var" | "const" => {
                p.declarators(k + 1, &mut found);
                if p.t[k].depth == 0 && p.is(k, "const") {
                    consts.extend(found.iter().map(|&j| p.str(j)));
                }
            }
            "function" | "class" => {
                let j = if p.is(k + 1, "*") { k + 2 } else { k + 1 };
                if p.kind(j) == Some(Kind::Name) && !p.is(j, "extends") {
                    found.push(j);
                }
            }
            "catch" if p.is(k + 1, "(") => {
                p.pattern(k + 2, &mut found);
            }
            _ => {}
        }
        for &j in &found {
            declared[j] = true;
        }
    }
    let wanted: HashSet<&str> = names.iter().copied().collect();
    let assigned = assigned(p, &declared, &wanted);
    names.iter().map(|s| !consts.contains(s) && assigned.contains(s)).collect()
}

/// The names of `wanted` with an occurrence that is an assignment target.
fn assigned<'a>(p: &Toks<'a>, declared: &[bool], wanted: &HashSet<&str>) -> HashSet<&'a str> {
    let n = p.t.len();
    let mut out = HashSet::new();
    // what each bracket of a destructuring assignment or for-in/of holds
    let mut stack: Vec<usize> = Vec::new();
    let mut targets: HashMap<usize, usize> = HashMap::new();
    for k in 0..n {
        if p.t[k].kind != Kind::Punct || p.t[k].end - p.t[k].start != 1 {
            continue;
        }
        match p.str(k) {
            "[" | "{" => stack.push(k),
            "]" | "}" => {
                if let Some(o) = stack.pop()
                    && (p.is(k + 1, "=") || p.is(k + 1, "of") || p.is(k + 1, "in"))
                {
                    targets.insert(o, k);
                }
            }
            _ => {}
        }
    }
    let mut inside = 0usize;
    for (k, &decl) in declared.iter().enumerate() {
        if let Some(&c) = targets.get(&k) {
            inside = inside.max(c);
        }
        if p.kind(k) != Some(Kind::Name) || decl || !wanted.contains(p.str(k)) || p.after_dot(k) {
            continue;
        }
        // the name with the parentheses around it
        let (mut a, mut b) = (k, k);
        while a > 0 && p.is(a - 1, "(") && p.is(b + 1, ")") {
            (a, b) = (a - 1, b + 1);
        }
        let next = p.t.get(b + 1).filter(|t| t.kind == Kind::Punct).map(|t| text(p.src, t));
        let by_op = next.is_some_and(|s| ASSIGN.contains(&s) || s == "++" || s == "--");
        let prefix = a > 0 && (p.is(a - 1, "++") || p.is(a - 1, "--"));
        let pattern = k < inside && !p.is(k + 1, ":");
        let for_head = (p.is(b + 1, "of") || p.is(b + 1, "in")) && a > 1 && p.is(a - 1, "(") && (p.is(a - 2, "for") || p.is(a - 2, "await"));
        if by_op || prefix || pattern || for_head {
            out.insert(p.str(k));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Toks, mutable};
    use crate::module_lex::lex;

    fn check(src: &str, names: &[&str]) -> Vec<bool> {
        let t = lex(src).unwrap();
        mutable(&Toks::new(src, &t), names)
    }

    #[test]
    fn a_name_is_mutable_when_some_occurrence_is_assigned() {
        let src = "let a = 1, b = 2; var c; function d() {} class E {} const f = 0; let g;
            function set(v) { a = v; c++; [g] = [v]; } for (d of []) ; f = 3; let { h, i: [j] } = o; ({ k: b } = o);";
        assert_eq!(check(src, &["a", "b", "c", "d", "E", "f", "g", "h", "j"]), [true, true, true, true, false, false, true, false, false]);
    }

    #[test]
    fn declarations_and_property_names_are_not_assignments() {
        let src = "let a = 1, b = { a: 2 }, c = f(a, b)\nlet d = x.a = 1; o.b = 2; function g(c) {} try {} catch ({ d }) {}";
        assert_eq!(check(src, &["a", "b", "c", "d"]), [false, false, false, false]);
    }

    #[test]
    fn parenthesized_targets_are_assignments() {
        let src = "let a, b, c, d, e, f; (a) = 1; (b)++; ((c)) += 1; for ((d) of []) ; --(e); f(a);";
        assert_eq!(check(src, &["a", "b", "c", "d", "e", "f"]), [true, true, true, true, true, false]);
    }

    #[test]
    fn patterns_nested_too_deeply_are_flagged() {
        let src = format!("let {}x{} = 0;", "[".repeat(300), "]".repeat(300));
        let t = lex(&src).unwrap();
        let p = Toks::new(&src, &t);
        mutable(&p, &["x"]);
        assert!(p.too_deep.get());
    }
}
