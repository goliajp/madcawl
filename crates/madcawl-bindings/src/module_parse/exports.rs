//! The export declarations of `module_parse.rs`.

use super::{Anonymous, ImportName, P, R};
use crate::module_lex::Kind;

impl P<'_> {
    pub(super) fn export(&mut self, k: usize) -> R<usize> {
        let j = k + 1;
        if self.p.is(j, "*") {
            self.export_star(k)
        } else if self.p.is(j, "{") {
            self.export_list(k)
        } else if self.p.is(j, "default") {
            self.export_default(k)
        } else {
            self.export_declaration(k)
        }
    }

    fn export_star(&mut self, k: usize) -> R<usize> {
        let j = k + 2;
        let (name, j) = if self.p.is(j, "as") { (Some(self.name(j + 1)?), j + 2) } else { (None, j) };
        let (req, end) = self.from(j)?;
        match name {
            Some(n) => self.exports.push((n, Err((req, ImportName::Namespace)))),
            None => self.stars.push(req),
        }
        self.edit(k, end - 1, ";");
        Ok(end)
    }

    fn export_declaration(&mut self, k: usize) -> R<usize> {
        let j = k + 1;
        let mut found = Vec::new();
        match self.p.kind(j).map(|_| self.p.str(j)).unwrap_or("") {
            "var" | "let" | "const" => _ = self.p.declarators(j + 1, &mut found),
            "async" | "function" | "class" => {
                let f = if self.p.is(j, "async") { self.want(j + 1, "function")? } else { j + 1 };
                let n = if self.p.is(f, "*") { f + 1 } else { f };
                found.push(n);
            }
            _ => return Err("unexpected token after 'export'".to_owned()),
        }
        for n in found {
            let name = self.ident(n)?;
            self.exports.push((name.clone(), Ok(name)));
        }
        Ok(self.edit(k, k, ""))
    }

    fn export_list(&mut self, k: usize) -> R<usize> {
        let mut j = k + 2;
        let mut names = Vec::new();
        while !self.p.is(j, "}") {
            let local = (j, self.name(j)?);
            let name = if self.p.is(j + 1, "as") { j += 2; self.name(j)? } else { local.1.clone() };
            names.push((name, local));
            j += 1;
            if self.p.is(j, ",") {
                j += 1;
            }
        }
        j += 1;
        let from = self.p.is(j, "from");
        let names = names.into_iter().map(|(n, (at, l))| if from { Ok((n, l)) } else { self.ident(at).map(|l| (n, l)) });
        let names = names.collect::<R<Vec<_>>>()?;
        let end = if from {
            let (req, end) = self.from(j)?;
            self.exports.extend(names.into_iter().map(|(n, l)| (n, Err((req, ImportName::Named(l))))));
            end
        } else {
            self.exports.extend(names.into_iter().map(|(n, l)| (n, Ok(l))));
            if self.p.is(j, ";") { j + 1 } else { j }
        };
        self.edit(k, end - 1, ";");
        Ok(end)
    }

    fn export_default(&mut self, k: usize) -> R<usize> {
        let j = k + 2;
        let f = if self.p.is(j, "async") && self.p.is(j + 1, "function") && !self.p.t[j + 1].nl { j + 1 } else { j };
        if !(self.p.is(f, "function") || self.p.is(f, "class")) {
            self.exports.push(("default".to_owned(), Ok("__madcawl_d".to_owned())));
            self.anonymous_default = Some(Anonymous::Late);
            return Ok(self.edit(k, k + 1, "const __madcawl_d ="));
        }
        let n = if self.p.is(f + 1, "*") { f + 2 } else { f + 1 };
        let named = self.p.kind(n) == Some(Kind::Name) && !self.p.is(n, "extends");
        let local = if named { self.p.str(n).to_owned() } else { "__madcawl_d".to_owned() };
        self.exports.push(("default".to_owned(), Ok(local)));
        self.edit(k, k + 1, "");
        if !named {
            let at = self.p.t[n - 1].end as usize;
            self.edits.push((at, at, " __madcawl_d"));
            self.anonymous_default = Some(if self.p.is(f, "class") { Anonymous::Late } else { Anonymous::Hoisted });
        }
        Ok(n)
    }
}
