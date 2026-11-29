//! What a module's names resolve to through re-exports and `export *`
//! (ResolveExport and GetExportedNames), and its namespace object.

use madcawl_js::{Engine, Owned};
use madcawl_str::DomString;

use crate::host::DomHost;
use crate::module_link::Failure;
use crate::module_parse::{Export, ImportName};

/// What an import resolves to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Binding {
    /// Getter `1` of module `0`.
    Local(u32, usize),
    Namespace(u32),
}

pub(crate) enum Found {
    Yes(Binding),
    No,
    Ambiguous,
}

impl<E: Engine> DomHost<E> {
    pub(crate) fn dep(&self, m: u32, req: usize) -> u32 {
        self.modules.list[m as usize].deps[req]
    }

    /// ResolveExport: what `name` of module `m` is.
    pub(crate) fn resolve(&self, m: u32, name: &str, seen: &mut Vec<(u32, String)>) -> Found {
        if seen.iter().any(|(x, n)| *x == m && n == name) {
            return Found::No;
        }
        seen.push((m, name.to_owned()));
        let Some(p) = self.modules.list[m as usize].parsed.as_ref() else { return Found::No };
        if let Some((_, ex)) = p.exports.iter().find(|(n, _)| n == name) {
            return match ex {
                Export::Local(g) => Found::Yes(Binding::Local(m, *g)),
                Export::Indirect(req, ImportName::Namespace) => Found::Yes(Binding::Namespace(self.dep(m, *req))),
                Export::Indirect(req, ImportName::Named(n)) => self.resolve(self.dep(m, *req), n, seen),
            };
        }
        if name == "default" {
            return Found::No;
        }
        let mut found = None;
        for &req in &p.stars {
            match self.resolve(self.dep(m, req), name, seen) {
                Found::Ambiguous => return Found::Ambiguous,
                Found::Yes(b) if found.is_some_and(|f| f != b) => return Found::Ambiguous,
                Found::Yes(b) => found = Some(b),
                Found::No => {}
            }
        }
        found.map_or(Found::No, Found::Yes)
    }

    /// GetExportedNames of module `m`.
    fn export_names(&self, m: u32, seen: &mut Vec<u32>, out: &mut Vec<String>) {
        if seen.contains(&m) {
            return;
        }
        seen.push(m);
        let Some(p) = self.modules.list[m as usize].parsed.as_ref() else { return };
        let star = seen.len() > 1;
        for (n, _) in &p.exports {
            if !(star && n == "default") && !out.contains(n) {
                out.push(n.clone());
            }
        }
        for &req in &p.stars {
            self.export_names(self.dep(m, req), seen, out);
        }
    }

    /// Module `m`'s namespace object, made the first time, with those of
    /// the modules it re-exports as namespaces.
    pub(crate) fn namespace(&mut self, e: &mut E, m: u32) -> Result<Owned<E::Value>, Failure<E>> {
        let mut todo = vec![m];
        while let Some(n) = todo.pop() {
            if std::mem::replace(&mut self.modules.list[n as usize].namespace, true) {
                continue;
            }
            let mut names = Vec::new();
            self.export_names(n, &mut Vec::new(), &mut names);
            names.sort();
            let (mut keys, mut pairs) = (Vec::new(), Vec::new());
            for name in names {
                let (owner, g) = match self.resolve(n, &name, &mut Vec::new()) {
                    Found::Yes(Binding::Local(o, g)) => (o, g as f64),
                    Found::Yes(Binding::Namespace(o)) => {
                        todo.push(o);
                        (o, -1.0)
                    }
                    _ => continue,
                };
                keys.push(e.string(DomString::from_wtf8(name.as_bytes())));
                pairs.extend([E::number(f64::from(owner)), E::number(g)]);
            }
            let kv: Vec<E::Value> = keys.iter().map(Owned::get).collect();
            let (ka, pa) = (e.new_array(self.realm, &kv), e.new_array(self.realm, &pairs));
            for k in keys {
                e.release(k);
            }
            let r = self.call_loader(e, 3, n, [ka.get(), pa.get(), E::undefined(), E::undefined()]);
            e.release(ka);
            e.release(pa);
            e.release(r?);
        }
        self.call_loader(e, 4, m, [E::undefined(); 4])
    }
}
