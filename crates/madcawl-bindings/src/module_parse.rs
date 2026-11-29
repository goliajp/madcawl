//! A module's import and export declarations, read off its tokens
//! (`module_lex.rs`), and its text with them taken out: each import
//! declaration and export list becomes `;`, `export` is dropped from a
//! declaration, `export default <expression>` declares `__madcawl_d`,
//! `import(` calls `__madcawl_m.i(` and `import.meta` reads
//! `__madcawl_m.meta`; a leading `#!` line is emptied. Line breaks stay
//! where they were, so the engine's line numbers are the file's.
//! `module_lower::lower` wraps the text into the function the module
//! loader runs (`module_link.rs`).
//!
//! A local binding is named only by an identifier; a string names an
//! imported or exported name. `import` followed by `(` is no call where
//! it names a method of a class or an object literal.
//!
//! Not supported: import attributes (a JSON or CSS module), and
//! top-level `await`, which the engine rejects as a syntax error.

use crate::module_lex::{Inside, Kind, LexError, hashbang_end, lex};
use crate::module_lower::{apply, unquote};
use crate::module_scan::{Toks, mutable};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ImportName {
    Named(String),
    /// `* as`
    Namespace,
}

#[derive(Debug)]
pub(crate) struct Import {
    pub local: String,
    pub req: usize,
    pub name: ImportName,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Export {
    /// The module's own binding, by its index in `locals`.
    Local(usize),
    /// A name of request `req`'s module.
    Indirect(usize, ImportName),
}

#[derive(Debug)]
pub(crate) struct Parsed {
    /// The specifiers, each once, in the order they first appear.
    pub requests: Vec<String>,
    pub imports: Vec<Import>,
    pub exports: Vec<(String, Export)>,
    /// The requests of `export * from`.
    pub stars: Vec<usize>,
    /// The bindings the module exports itself, which the loader reads by
    /// index: the name, and whether it may change after its declaration.
    pub locals: Vec<(String, bool)>,
    /// Some import binding may be the target of an assignment.
    pub assigns_import: bool,
    /// How the default export, a function or class with no name of its
    /// own, gets the name "default".
    pub anonymous_default: Option<Anonymous>,
    pub body: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anonymous {
    /// A function declaration: before the body runs.
    Hoisted,
    /// A class or an expression: once the body ran.
    Late,
}

struct P<'a> {
    p: Toks<'a>,
    edits: Vec<(usize, usize, &'static str)>,
    requests: Vec<String>,
    imports: Vec<Import>,
    exports: Vec<(String, Source)>,
    stars: Vec<usize>,
    anonymous_default: Option<Anonymous>,
}

type R<T> = Result<T, String>;

/// An export's local name, or the request and name it comes from.
type Source = Result<String, (usize, ImportName)>;

/// `src` as a module, or why it is no module.
pub(crate) fn parse(src: &str) -> R<Parsed> {
    let t = lex(src).map_err(|LexError(at)| format!("unexpected end of input or bracket at offset {at}"))?;
    let p = Toks::new(src, &t);
    let mut s = P { p, edits: Vec::new(), requests: Vec::new(), imports: Vec::new(), exports: Vec::new(), stars: Vec::new(), anonymous_default: None };
    // the body runs inside a function, where a `#!` line is no comment
    if let Some(end) = hashbang_end(src) {
        s.edits.push((0, end, ""));
    }
    let mut k = 0;
    while k < t.len() {
        let top = t[k].depth == 0 && !s.p.after_dot(k);
        k = match t[k].kind {
            Kind::Name if s.p.is(k, "import") && !s.p.after_dot(k) && s.p.is(k + 1, "(") && !s.method(k) => s.edit(k, k, "__madcawl_m.i"),
            Kind::Name if s.p.is(k, "import") && !s.p.after_dot(k) && s.p.is(k + 1, ".") && s.p.is(k + 2, "meta") => {
                s.edit(k, k + 2, "__madcawl_m.meta")
            }
            Kind::Name if top && s.p.is(k, "import") => s.import(k)?,
            Kind::Name if top && s.p.is(k, "export") => s.export(k)?,
            _ => k + 1,
        };
    }
    s.finish(src)
}

impl P<'_> {
    /// Replace tokens `a..=b` with `with`; the token after them.
    fn edit(&mut self, a: usize, b: usize, with: &'static str) -> usize {
        self.edits.push((self.p.t[a].start as usize, self.p.t[b].end as usize, with));
        b + 1
    }

    /// Whether `import` at `k`, before `(`, names a method: it is in a
    /// class body or begins an object literal's property, and a `{`
    /// follows its parameters.
    fn method(&self, k: usize) -> bool {
        let t = self.p.t;
        let at_property = match t[k].inside {
            Inside::Class => true,
            Inside::Object => k > 0 && ["{", ",", "async", "get", "set", "*"].iter().any(|s| self.p.is(k - 1, s)),
            Inside::Other => false,
        };
        let d = t[k + 1].depth;
        let close = (k + 2..t.len()).find(|&j| t[j].depth == d && self.p.is(j, ")"));
        at_property && close.is_some_and(|j| self.p.is(j + 1, "{"))
    }

    fn want(&self, k: usize, s: &str) -> R<usize> {
        if self.p.is(k, s) { Ok(k + 1) } else { Err(format!("expected '{s}'")) }
    }

    fn string(&self, k: usize) -> R<String> {
        match self.p.kind(k) {
            Some(Kind::Str) => Ok(unquote(self.p.str(k))),
            _ => Err("expected a string".to_owned()),
        }
    }

    /// An imported or exported name: a name or a string.
    fn name(&self, k: usize) -> R<String> {
        match self.p.kind(k) {
            Some(Kind::Name) => Ok(self.p.str(k).to_owned()),
            _ => self.string(k),
        }
    }

    /// A local binding's name: an identifier.
    fn ident(&self, k: usize) -> R<String> {
        match self.p.kind(k) {
            Some(Kind::Name) => Ok(self.p.str(k).to_owned()),
            _ => Err("expected an identifier".to_owned()),
        }
    }

    fn request(&mut self, spec: String) -> usize {
        self.requests.iter().position(|r| *r == spec).unwrap_or_else(|| {
            self.requests.push(spec);
            self.requests.len() - 1
        })
    }

    /// `from "specifier"` and what may follow it at `k`; the request and
    /// the token after the declaration.
    fn from(&mut self, k: usize) -> R<(usize, usize)> {
        let k = self.want(k, "from")?;
        let spec = self.string(k)?;
        Ok((self.request(spec), self.end(k + 1)?))
    }

    /// Past import attributes, refused, and a `;`.
    fn end(&self, k: usize) -> R<usize> {
        if (self.p.is(k, "with") || self.p.is(k, "assert")) && self.p.is(k + 1, "{") && !self.p.is(k + 2, "}") {
            return Err("import attributes are not supported".to_owned());
        }
        let k = if self.p.is(k, "with") || self.p.is(k, "assert") { k + 3 } else { k };
        Ok(if self.p.is(k, ";") { k + 1 } else { k })
    }

    fn import(&mut self, k: usize) -> R<usize> {
        let mut j = k + 1;
        let mut names = Vec::new();
        if self.p.kind(j) == Some(Kind::Str) {
            let spec = self.string(j)?;
            self.request(spec);
            let end = self.end(j + 1)?;
            self.edit(k, end - 1, ";");
            return Ok(end);
        }
        if self.p.kind(j) == Some(Kind::Name) && (!self.p.is(j, "from") || self.p.is(j + 1, "from")) {
            names.push((self.p.str(j).to_owned(), ImportName::Named("default".to_owned())));
            j += 1;
            if self.p.is(j, ",") {
                j += 1;
            }
        }
        if self.p.is(j, "*") {
            j = self.want(j + 1, "as")?;
            names.push((self.ident(j)?, ImportName::Namespace));
            j += 1;
        } else if self.p.is(j, "{") {
            j += 1;
            while !self.p.is(j, "}") {
                let name = self.name(j)?;
                if self.p.is(j + 1, "as") {
                    j += 2;
                }
                let local = self.ident(j)?;
                names.push((local, ImportName::Named(name)));
                j += 1;
                if self.p.is(j, ",") {
                    j += 1;
                }
            }
            j += 1;
        }
        let (req, end) = self.from(j)?;
        self.imports.extend(names.into_iter().map(|(local, name)| Import { local, req, name }));
        self.edit(k, end - 1, ";");
        Ok(end)
    }

    fn finish(self, src: &str) -> R<Parsed> {
        let mut locals: Vec<String> = Vec::new();
        let mut exports = Vec::new();
        for (name, what) in self.exports {
            if exports.iter().any(|(n, _)| *n == name) {
                return Err(format!("duplicate export '{name}'"));
            }
            let e = match what {
                Ok(l) => match self.imports.iter().find(|i| i.local == l) {
                    Some(i) => Export::Indirect(i.req, i.name.clone()),
                    None => Export::Local(locals.iter().position(|x| *x == l).unwrap_or_else(|| {
                        locals.push(l);
                        locals.len() - 1
                    })),
                },
                Err((req, n)) => Export::Indirect(req, n),
            };
            exports.push((name, e));
        }
        let names: Vec<&str> = locals.iter().map(String::as_str).collect();
        let changes = mutable(&self.p, &names);
        let imported: Vec<&str> = self.imports.iter().map(|i| i.local.as_str()).collect();
        let assigns_import = mutable(&self.p, &imported).contains(&true);
        if self.p.too_deep.get() {
            return Err("binding patterns are nested too deeply".to_owned());
        }
        let body = apply(src, &self.edits);
        let locals = locals.into_iter().zip(changes).collect();
        let (requests, imports, stars, anonymous_default) = (self.requests, self.imports, self.stars, self.anonymous_default);
        Ok(Parsed { requests, imports, exports, stars, locals, assigns_import, anonymous_default, body })
    }
}

mod exports;
#[cfg(test)]
mod tests;
