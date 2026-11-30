//! A document's styles from its stylesheets, inline and linked, the
//! linked ones parsed once through a `SheetCache` and found there before
//! their bytes are read when the loader can name them; and a cascade that
//! owns its stylesheets, kept to restyle a document as it changes.

use std::borrow::Cow;
use std::sync::Arc;

use madcawl_dom::{Dom, NodeId};
use madcawl_html::Encoding;

use crate::Span;
use crate::bytes::decode_stylesheet_borrowed;
use crate::sheet::Stylesheet;

use super::{
    Cascade, Change, Device, ElementStates, LinkKey, Origin, Restyled, Scope, SheetCache, SheetSource, Styles,
    matches_media, sheet_sources, ua_sheet,
};

/// Where a page's linked stylesheets come from.
pub trait LinkedSheets {
    /// A name for the bytes `fetch(link)` would give now, told without
    /// reading them: two equal names stand for equal bytes. `None` when
    /// the loader cannot tell.
    fn identity(&mut self, link: &LinkKey) -> Option<Vec<u8>>;

    /// The bytes of the stylesheet `link` names.
    fn fetch(&mut self, link: &LinkKey) -> Option<Fetched<'_>>;
}

/// A linked stylesheet's bytes, and the name (`identity`) they were read
/// under when the read can vouch the name stands for these bytes.
pub struct Fetched<'a> {
    pub bytes: Cow<'a, [u8]>,
    pub identity: Option<Vec<u8>>,
}

/// The styles `style_document_shared` gives, a linked sheet's bytes
/// decoded with the document's `encoding` as the fallback, and a sheet
/// the cache holds under the name its loader gives found without
/// reading it.
pub fn style_document_cached(
    dom: &Dom,
    device: Device,
    encoding: Encoding,
    links: &mut dyn LinkedSheets,
    cache: &SheetCache,
    scope: Scope,
) -> Styles {
    let sheets = document_sheets_cached(dom, device, encoding, links, cache, scope);
    cascade(device, &sheets).compute(dom)
}

/// The author stylesheets `style_document_cached` styles `dom` with, in
/// order.
pub fn document_sheets_cached(
    dom: &Dom,
    device: Device,
    encoding: Encoding,
    links: &mut dyn LinkedSheets,
    cache: &SheetCache,
    scope: Scope,
) -> Vec<Arc<Stylesheet>> {
    document_sheets_cached_except(dom, device, encoding, links, cache, scope, &|_, alternate| alternate)
}

/// [`document_sheets_cached`] without the sheets `off` names, told each
/// sheet's element and whether it is an alternative style sheet: those
/// script disabled, and the alternative ones it did not enable.
pub fn document_sheets_cached_except(
    dom: &Dom,
    device: Device,
    encoding: Encoding,
    links: &mut dyn LinkedSheets,
    cache: &SheetCache,
    scope: Scope,
    off: &dyn Fn(NodeId, bool) -> bool,
) -> Vec<Arc<Stylesheet>> {
    sheets_with(dom, device, &mut |source, applies| {
        if !applies || off(source.node(), source.alternate()) {
            return None;
        }
        source_sheet_cached(source, encoding, links, cache, scope)
    })
}

/// The parsed stylesheet of `source`, through `cache`: a linked one's
/// bytes decoded with `encoding` as the fallback, found by the name its
/// loader gives without reading them when the cache holds it.
pub fn source_sheet_cached(
    source: SheetSource,
    encoding: Encoding,
    links: &mut dyn LinkedSheets,
    cache: &SheetCache,
    scope: Scope,
) -> Option<Arc<Stylesheet>> {
    match source {
        SheetSource::Inline { text, .. } => cache.get(scope, text).ok(),
        SheetSource::Link { key, .. } => {
            // the text depends on the fallback encoding as well as the bytes
            let name = |mut id: Vec<u8>| {
                id.push(0);
                id.extend_from_slice(encoding.name().as_bytes());
                id
            };
            if let Some(s) = links
                .identity(&key)
                .and_then(|id| cache.get_known(scope, &name(id)))
            {
                return Some(s);
            }
            let f = links.fetch(&key)?;
            let (text, _) = decode_stylesheet_borrowed(&f.bytes, None, Some(encoding));
            let id = f.identity.map(name);
            cache.get_as(scope, text, id.as_deref()).ok()
        }
    }
}

/// The styles `style_document` gives, the stylesheets parsed once for
/// the pages of `scope` that have them and held in `cache`.
pub fn style_document_shared(
    dom: &Dom,
    device: Device,
    load: &mut dyn FnMut(&str) -> Option<String>,
    cache: &SheetCache,
    scope: Scope,
) -> Styles {
    style_parsed_by(dom, device, load, &mut |t| cache.get(scope, t).ok())
}

pub(super) fn style_parsed_by(
    dom: &Dom,
    device: Device,
    load: &mut dyn FnMut(&str) -> Option<String>,
    parse: &mut dyn FnMut(String) -> Option<Arc<Stylesheet>>,
) -> Styles {
    style_with(dom, device, &mut |source, applies| {
        if source.alternate() {
            return None;
        }
        let text = match source {
            SheetSource::Inline { text, .. } => Some(text),
            SheetSource::Link { key, .. } => load(&key.href),
        };
        text.filter(|_| applies).and_then(&mut *parse)
    })
}

/// The styles of `dom` from the sheet `sheet` gives for each of its
/// stylesheet sources, told whether the source's `media` matches.
fn style_with(
    dom: &Dom,
    device: Device,
    sheet: &mut dyn FnMut(SheetSource, bool) -> Option<Arc<Stylesheet>>,
) -> Styles {
    let sheets = sheets_with(dom, device, sheet);
    cascade(device, &sheets).compute(dom)
}

fn sheets_with(
    dom: &Dom,
    device: Device,
    sheet: &mut dyn FnMut(SheetSource, bool) -> Option<Arc<Stylesheet>>,
) -> Vec<Arc<Stylesheet>> {
    let mut sheets = Vec::new();
    for s in sheet_sources(dom) {
        let media = match &s {
            SheetSource::Inline { media, .. } | SheetSource::Link { media, .. } => media,
        };
        let applies = media
            .as_deref()
            .is_none_or(|m| matches_media(m, Span::new(0, m.len()), &device));
        if let Some(sheet) = sheet(s, applies) {
            sheets.push(sheet);
        }
    }
    sheets
}

/// The user agent stylesheet, then `sheets` as the author's.
fn cascade(device: Device, sheets: &[Arc<Stylesheet>]) -> Cascade<'_> {
    let mut c = Cascade::new(device);
    c.add(ua_sheet(), Origin::UserAgent);
    for s in sheets {
        c.add(s, Origin::Author);
    }
    c
}

/// A cascade over the user agent stylesheet and author stylesheets it
/// owns, which never change: styles it made it restyles incrementally.
pub struct KeptCascade {
    // declared first, so dropped before the sheets it borrows
    cascade: Cascade<'static>,
    sheets: Vec<Arc<Stylesheet>>,
    device: Device,
}

impl KeptCascade {
    pub fn new(device: Device, sheets: Vec<Arc<Stylesheet>>) -> Self {
        let mut c: Cascade<'static> = Cascade::new(device);
        c.add(ua_sheet(), Origin::UserAgent);
        for s in &sheets {
            // SAFETY: the sheet lives in an `Arc` this value holds, unchanged,
            // until after the cascade is dropped (declared first), and only
            // owned values leave the cascade (styles, restyle counts)
            c.add(unsafe { &*Arc::as_ptr(s) }, Origin::Author);
        }
        KeptCascade { cascade: c, sheets, device }
    }

    /// Whether it is over `sheets`, the same parsed sheets in the same
    /// order, for `device`.
    pub fn is_over(&self, device: Device, sheets: &[Arc<Stylesheet>]) -> bool {
        self.device == device && self.sheets.len() == sheets.len() && self.sheets.iter().zip(sheets).all(|(a, b)| Arc::ptr_eq(a, b))
    }

    pub fn compute(&self, dom: &Dom) -> Styles {
        self.cascade.compute(dom)
    }

    /// `Cascade::restyle` of styles it made.
    pub fn restyle(&self, dom: &Dom, styles: &mut Styles, states: &ElementStates, changes: &[Change]) -> Restyled {
        self.cascade.restyle(dom, styles, states, changes)
    }
}
