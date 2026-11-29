//! The DOM Standard's `textContent` of a node, read and written.

use madcawl_dom::{NodeId, NodeKind};
use madcawl_js::Engine;
use madcawl_str::DomString;

use super::document::full;
use crate::convert::Thrown;
use crate::host::DomHost;

pub(crate) fn text_content<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<DomString>, Thrown> {
    let dom = &h.dom;
    Ok(match dom.kind(this) {
        NodeKind::Document | NodeKind::Doctype => None,
        k if k.is_char_data() => dom.text(this).cloned(),
        _ => {
            let mut b = Vec::new();
            for n in dom.descendants(this) {
                if dom.kind(n) == NodeKind::Text {
                    dom.text(n).expect("a text node").write_wtf8(&mut b);
                }
            }
            Some(DomString::from_wtf8(&b))
        }
    })
}

pub(crate) fn set_text_content<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    this: NodeId,
    value: Option<DomString>,
) -> Result<(), Thrown> {
    let value = value.unwrap_or_else(DomString::empty);
    let dom = &mut h.dom;
    match dom.kind(this) {
        NodeKind::Document | NodeKind::Doctype => Ok(()),
        k if k.is_char_data() => {
            if dom.set_text(this, value) { Ok(()) } else { Err(full(e, h)) }
        }
        _ => {
            let t = if value.is_empty() { None } else { Some(dom.new_text(value)) };
            if t == Some(None) {
                return Err(full(e, h));
            }
            // the standard's replace all: one record
            dom.begin_script_op();
            while let Some(c) = dom.first_child(this) {
                dom.remove_node(c);
            }
            if let Some(Some(t)) = t {
                dom.insert_node(this, t, None);
            }
            dom.end_script_op();
            if t.is_some() {
                h.nodes_inserted(e, this, &[]);
            }
            Ok(())
        }
    }
}
