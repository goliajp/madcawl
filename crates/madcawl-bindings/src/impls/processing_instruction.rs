use madcawl_dom::NodeId;
use madcawl_js::Engine;
use madcawl_str::DomString;

use crate::convert::{Thrown, throw_dom};
use crate::host::DomHost;

pub(crate) fn create_processing_instruction<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    this: NodeId,
    target: DomString,
    data: DomString,
) -> Result<NodeId, Thrown> {
    let mut bytes = Vec::new();
    target.write_wtf8(&mut bytes);
    let Some(name) = std::str::from_utf8(&bytes).ok().filter(|s| is_xml_name(s)) else {
        return Err(throw_dom(e, h, "InvalidCharacterError", "the target is not an XML name"));
    };
    let units = data.units();
    if units.zip(data.units().skip(1)).any(|pair| pair == (b'?' as u16, b'>' as u16)) {
        return Err(throw_dom(e, h, "InvalidCharacterError", "the data contains ?>"));
    }
    h.dom.in_document(this, |d| d.new_processing_instruction(name, data))
        .ok_or_else(|| super::document::full(e, h))
}

pub(crate) fn target<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<DomString, Thrown> {
    Ok(h.dom.pi_target(this).expect("a target").to_dom_string())
}

fn is_xml_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(is_xml_name_start)
        && chars.all(|c| {
            is_xml_name_start(c) || matches!(c, '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
        })
}

fn is_xml_name_start(c: char) -> bool {
    matches!(c, ':' | '_' | 'A'..='Z' | 'a'..='z'
        | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}'
        | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
}
