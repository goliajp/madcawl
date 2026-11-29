//! An object that is no error, as a console note or an uncaught
//! exception shows it: an Event by its type and target, a node by its
//! name, a Storage by its items as the host keeps them, a typed array
//! or a String wrapper as `Uint8Array(3) [1, 2, 3]`,
//! and any other object by its own enumerable data properties, read
//! through the realm's builtins (`Builtins::own_data`), so that no getter
//! or proxy trap runs. A property's value is an object read the
//! same way down to `MAX_DEPTH`, an error as `name: message`; at most
//! `MAX_KEYS` properties of one object are shown, each value at most
//! `MAX_VALUE` chars.

use madcawl_dom::{NodeId, NodeKind};
use madcawl_js::{Engine, OwnData, ValueKind};
use madcawl_str::DomString;

use crate::event::Held;
use crate::generated::{DOMExceptionClass, EventClass, NodeClass, StorageClass};
use crate::host::DomHost;
use crate::report::{joined, text};
use crate::side::SideData;

/// The most levels of objects within objects read.
const MAX_DEPTH: u32 = 2;
/// The most properties of one object shown.
const MAX_KEYS: usize = 16;
/// The longest value shown, in chars.
const MAX_VALUE: usize = 256;

impl<E: Engine> DomHost<E> {
    /// Object `x`, no error, as text, read through `realm`'s builtins.
    pub(crate) fn describe_object(&mut self, e: &mut E, realm: E::Realm, x: E::Value) -> String {
        self.object_text(e, realm, x, 0)
    }

    fn object_text(&mut self, e: &mut E, realm: E::Realm, x: E::Value, depth: u32) -> String {
        if let Some(obj) = e.host_of(x, &NodeClass::<E>::DEF)
            && self.sides.of(obj).is_none()
        {
            return self.node_text(self.node(obj));
        }
        if let Some(r) = e.host_of(x, &EventClass::<E>::DEF).and_then(|obj| self.sides.of(obj)) {
            let ev = self.event(r);
            let ty = text(&ev.ty.to_dom_string(), MAX_VALUE);
            let target = match &ev.target {
                Some(Held::Node(n)) => self.node_text(n.id()),
                Some(Held::Window(_)) => "window".to_owned(),
                Some(Held::Side(_)) => "an object".to_owned(),
                None => return format!("Event type=\"{ty}\""),
            };
            return format!("Event type=\"{ty}\" target={target}");
        }
        if let Some(r) = e.host_of(x, &StorageClass::<E>::DEF).and_then(|obj| self.sides.of(obj))
            && let SideData::Storage(k) = self.sides.get(r).data
        {
            return self.storage_text(k);
        }
        if depth == MAX_DEPTH {
            return "{…}".to_owned();
        }
        let Some(OwnData { array, label, more, entries }) = e.own_data(realm, x, MAX_KEYS) else {
            return "an object".to_owned();
        };
        let mut out = label.map_or_else(String::new, |l| text(&l, MAX_VALUE) + " ");
        out.push(if array { '[' } else { '{' });
        for (i, (key, v)) in entries.into_iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            if !array {
                out.push_str(&text(&key, MAX_VALUE));
                out.push_str(": ");
            }
            let value = self.value_text(e, realm, v.get(), depth + 1);
            e.release(v);
            push_cut(&mut out, &value);
        }
        if more {
            out.push_str(", …");
        }
        out.push(if array { ']' } else { '}' });
        out
    }

    /// A property's value: a string quoted, an error as `name: message`.
    fn value_text(&mut self, e: &mut E, realm: E::Realm, v: E::Value, depth: u32) -> String {
        match e.kind(v) {
            ValueKind::String => format!("\"{}\"", e.as_string(v).map_or_else(String::new, |s| text(&s, MAX_VALUE))),
            ValueKind::Symbol => "a symbol".to_owned(),
            ValueKind::Function => "a function".to_owned(),
            ValueKind::Object => self.error_text(e, realm, v).unwrap_or_else(|| self.object_text(e, realm, v, depth)),
            _ => e.to_string(self, v).map_or_else(String::new, |s| text(&s, MAX_VALUE)),
        }
    }

    fn error_text(&mut self, e: &mut E, realm: E::Realm, v: E::Value) -> Option<String> {
        let side = e.host_of(v, &DOMExceptionClass::<E>::DEF).and_then(|obj| self.sides.of(obj));
        if let Some(SideData::DomException(d)) = side.map(|r| &self.sides.get(r).data) {
            return Some(joined(Some(&d.name), Some(&d.message)));
        }
        let info = e.error_info(realm, v, MAX_VALUE, 0)?;
        Some(joined(info.name.as_ref(), info.message.as_ref()))
    }

    fn storage_text(&mut self, k: crate::storage::Kind) -> String {
        let area = self.nav.storage.area(k);
        let mut out = String::from("Storage {");
        for (i, key) in area.keys().take(MAX_KEYS).enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&text(key, MAX_VALUE));
            out.push_str(": ");
            let value = format!("\"{}\"", text(area.get(key).expect("a listed key"), MAX_VALUE));
            push_cut(&mut out, &value);
        }
        if area.len() > MAX_KEYS {
            out.push_str(", …");
        }
        out.push('}');
        out
    }

    fn node_text(&self, n: NodeId) -> String {
        match self.dom.kind(n) {
            NodeKind::Element => {
                let name: DomString = self.dom.local_name(n).expect("an element's name").to_dom_string();
                format!("<{}>", text(&name, MAX_VALUE))
            }
            NodeKind::Text => "#text".to_owned(),
            NodeKind::Document => "#document".to_owned(),
            _ => "a node".to_owned(),
        }
    }
}

/// `value` after `out`, cut to `MAX_VALUE` chars.
fn push_cut(out: &mut String, value: &str) {
    match value.char_indices().nth(MAX_VALUE) {
        Some((cut, _)) => {
            out.push_str(&value[..cut]);
            out.push('…');
        }
        None => out.push_str(value),
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_VALUE, push_cut};

    #[test]
    fn a_long_value_is_cut() {
        let mut out = String::from("{a: ");
        push_cut(&mut out, &"x".repeat(MAX_VALUE + 3));
        assert_eq!(out.chars().count(), 4 + MAX_VALUE + 1);
        assert!(out.ends_with("x…"));
    }
}
