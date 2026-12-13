use madcawl_dom::NodeId;
use madcawl_js::Engine;
use madcawl_str::DomString;

use crate::convert::Thrown;
use crate::host::DomHost;

pub(crate) fn name<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<DomString, Thrown> {
    Ok(h.dom.doctype(this).expect("a doctype")[0].clone())
}

pub(crate) fn public_id<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<DomString, Thrown> {
    Ok(h.dom.doctype(this).expect("a doctype")[1].clone())
}

pub(crate) fn system_id<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<DomString, Thrown> {
    Ok(h.dom.doctype(this).expect("a doctype")[2].clone())
}
