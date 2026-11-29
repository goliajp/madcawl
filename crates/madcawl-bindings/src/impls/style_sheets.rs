//! The members of CSSOM's StyleSheetList, StyleSheet, CSSStyleSheet,
//! MediaList, CSSRuleList, CSSRule and CSSStyleRule (`sheets.rs` and
//! `sheet_parts.rs` keep the objects), and the `sheet` of `<link>` and
//! `<style>` and `document.styleSheets`.

use madcawl_css::style::{rule_css, rule_type, serialize_media};
use madcawl_dom::NodeId;
use madcawl_js::Engine;
use madcawl_str::DomString;

use crate::convert::{Any, Thrown, plain, throw_dom};
use crate::host::DomHost;
use crate::sheets::{MEDIA, RULES};
use crate::side::SideRef;

fn dom_string(s: &str) -> DomString {
    DomString::from_wtf8(s.as_bytes())
}

/// The `sheet` of a `<link>` or `<style>`.
pub(crate) fn sheet<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<Option<SideRef>, Thrown> {
    Ok(h.sheet_of(this))
}

/// `document.styleSheets`: the same list while the document lives.
pub(crate) fn style_sheets<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: NodeId) -> Result<SideRef, Thrown> {
    Ok(h.sheet_list(this))
}

pub(crate) mod style_sheet_list {
    use super::*;

    pub(crate) fn length<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<u32, Thrown> {
        Ok(u32::try_from(h.sheet_nodes().len()).unwrap_or(u32::MAX))
    }

    pub(crate) fn item<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef, i: u32) -> Result<Option<SideRef>, Thrown> {
        let el = h.sheet_nodes().get(i as usize).copied();
        Ok(el.and_then(|el| h.sheet_of(el)))
    }
}

pub(crate) mod style_sheet {
    use super::*;

    pub(crate) fn r#type<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
        Ok(dom_string("text/css"))
    }

    /// A link's location, resolved when the sheet was made; null for an
    /// inline sheet.
    pub(crate) fn href<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Option<DomString>, Thrown> {
        Ok(h.snap(this).href.clone())
    }

    /// The element, while the sheet is its.
    pub(crate) fn owner_node<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Option<NodeId>, Thrown> {
        let s = h.sheet_obj(this);
        Ok(s.node().filter(|_| !s.detached))
    }

    pub(crate) fn parent_style_sheet<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<Option<SideRef>, Thrown> {
        Ok(None)
    }

    pub(crate) fn title<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Option<DomString>, Thrown> {
        Ok(h.sheet_title(this))
    }

    pub(crate) fn media<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
        Ok(h.sheet_part(this, MEDIA))
    }

    pub(crate) fn disabled<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
        Ok(h.sheet_obj(this).disabled)
    }

    pub(crate) fn set_disabled<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, v: bool) -> Result<(), Thrown> {
        h.set_sheet_disabled(this, v);
        Ok(())
    }
}

pub(crate) mod css_style_sheet {
    use super::*;

    pub(crate) fn owner_rule<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<Any<E>, Thrown> {
        Ok(Any(plain::<E>(E::null())))
    }

    /// A SecurityError for a sheet whose response was opaque: fetched
    /// no-cors from another origin, no CORS check let script read it.
    pub(crate) fn css_rules<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
        if h.snap(this).opaque {
            return Err(throw_dom(e, h, "SecurityError", "the style sheet is from another origin"));
        }
        Ok(h.sheet_part(this, RULES))
    }
}

pub(crate) mod media_list {
    use super::*;

    /// The sheet's media serialized, each query apart: split at the
    /// commas outside parentheses.
    fn queries<E: Engine>(h: &mut DomHost<E>, this: SideRef) -> Vec<String> {
        let sheet = h.part_sheet(this);
        let text = serialize_media(&h.sheet_media(sheet));
        let (mut out, mut depth, mut at) = (Vec::new(), 0u32, 0);
        for (i, c) in text.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    out.push(text[at..i].trim().to_owned());
                    at = i + 1;
                }
                _ => {}
            }
        }
        out.push(text[at..].trim().to_owned());
        out.retain(|q| !q.is_empty());
        out
    }

    pub(crate) fn media_text<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
        Ok(dom_string(&queries(h, this).join(", ")))
    }

    pub(crate) fn to_string<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
        media_text(e, h, this)
    }

    pub(crate) fn length<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<u32, Thrown> {
        Ok(u32::try_from(queries(h, this).len()).unwrap_or(u32::MAX))
    }

    pub(crate) fn item<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, i: u32) -> Result<Option<DomString>, Thrown> {
        Ok(queries(h, this).get(i as usize).map(|q| dom_string(q)))
    }
}

pub(crate) mod css_rule_list {
    use super::*;

    pub(crate) fn length<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<u32, Thrown> {
        let n = h.snap(h.part_sheet(this)).sheet.rules().len();
        Ok(u32::try_from(n).unwrap_or(u32::MAX))
    }

    pub(crate) fn item<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, i: u32) -> Result<Option<SideRef>, Thrown> {
        let sheet = h.part_sheet(this);
        Ok(h.rule_of(sheet, i))
    }
}

pub(crate) mod css_rule {
    use super::*;

    pub(crate) fn css_text<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
        let mut out = String::new();
        h.with_rule(this, |s, r| rule_css(s, r, &mut out));
        Ok(dom_string(&out))
    }

    pub(crate) fn r#type<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<u16, Thrown> {
        Ok(h.with_rule(this, |_, r| rule_type(r)))
    }

    pub(crate) fn parent_rule<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<Any<E>, Thrown> {
        Ok(Any(plain::<E>(E::null())))
    }

    pub(crate) fn parent_style_sheet<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Option<SideRef>, Thrown> {
        Ok(Some(h.part_sheet(this)))
    }
}

pub(crate) mod css_style_rule {
    use super::*;

    pub(crate) fn selector_text<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
        let text = h.with_rule(this, madcawl_css::style::selector_text);
        Ok(dom_string(&text.unwrap_or_default()))
    }
}
