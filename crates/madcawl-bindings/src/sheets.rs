//! CSSOM's style sheets: `document.styleSheets`, a `<style>` or
//! `<link>` element's `sheet`, and a sheet's `media` and `cssRules`
//! (`sheet_parts.rs`). An element has a sheet while it names one: a
//! `<style>` of CSS type in the document, or a `<link rel=stylesheet>` in
//! the document whose sheet the embedder handed over
//! (`DomHost::set_linked_sheets`), so a link has one once it has loaded
//! and none when its fetch failed. A sheet is what its element named when
//! it was made: its rules, location, title and media are read then. When
//! the element names another one (a `<style>`'s text changed, a link's
//! `href` or bytes did) or leaves the document, even to come back, the
//! element's sheet is a new one; the old one keeps its rules, has no
//! owner node, and is let go of by the element, so it lives while script
//! holds it. That is found when script next reads the element's sheet:
//! how often the element left the document (`Dom::times_left`), a
//! link's `href` and the version of the bytes handed over for it, and
//! for an inline sheet the tree and text versions tell whether anything
//! changed, and only then is its text compared. While a sheet is its
//! element's, its title and media are the element's attributes now; then
//! they are what they were when it stopped being so. A sheet script
//! disabled is left out of the cascade computed styles run
//! (`computed_style.rs`); an alternative style sheet's, of a
//! `<link rel="alternate stylesheet">`, starts disabled.
//!
//! Not done: `<style>` in a shadow tree is not looked at.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use madcawl_css::Stylesheet;
use madcawl_css::style::{Cors, LinkKey, Scope, SheetCache, SheetOwner, SheetSource, rel_has, sheet_owner, sheet_source, source_sheet_cached};
use madcawl_dom::NodeId;
use madcawl_html::Encoding;
use madcawl_js::{ClassDef, Engine};
use madcawl_str::{DomString, atom};

use crate::attr::PerElement;
use crate::event::Held;
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

/// Which object one is: a sheet, the document's sheet list, a sheet's
/// media list, its rule list, and from `RULE` its rules, two parts an
/// index (a style rule's odd).
pub(crate) const SHEET: u32 = 0;
pub(crate) const LIST: u32 = 1;
pub(crate) const MEDIA: u32 = 2;
pub(crate) const RULES: u32 = 3;
pub(crate) const RULE: u32 = 4;

/// What a sheet was made from.
pub(crate) struct Snap {
    pub sheet: Arc<Stylesheet>,
    /// A link's `href` as written and CORS mode, and the version of its
    /// bytes; `None` inline
    link: Option<(LinkKey, u64)>,
    /// A link's location, resolved
    pub href: Option<DomString>,
    pub title: Option<DomString>,
    pub media: String,
    /// A link whose response was opaque: its rules are not script's to
    /// read
    pub opaque: bool,
    /// `Dom::times_left` of the element, and the tree and text versions
    /// last checked
    left: u32,
    stamp: (u64, u64),
}

pub(crate) struct SheetObj {
    /// The element (the document for the list); a part of a sheet that
    /// is no element's any more holds that sheet instead.
    pub owner: Held,
    /// Where it is among its element's objects: `(0, SHEET)` for the
    /// element's sheet and `(0, LIST)` for the list; a part's sheet's
    /// generation and the part.
    pub key: (u32, u32),
    /// A sheet's generation; a part's sheet, by a count
    pub generation: u32,
    pub sheet: Option<Held>,
    pub snap: Option<Box<Snap>>,
    pub disabled: bool,
    /// An alternative style sheet's, disabled until script enables it
    pub alternate: bool,
    /// A sheet or part its element let go of
    pub detached: bool,
}

impl SheetObj {
    pub(crate) fn new(owner: Held, generation: u32, part: u32) -> SheetObj {
        let key = (generation, part);
        SheetObj { owner, key, generation, sheet: None, snap: None, disabled: false, alternate: false, detached: false }
    }

    pub(crate) fn part(&self) -> u32 {
        self.key.1
    }

    /// Its element, while it is one of an element's objects.
    pub(crate) fn node(&self) -> Option<NodeId> {
        match &self.owner {
            Held::Node(n) => Some(n.id()),
            _ => None,
        }
    }

    pub(crate) fn held(&self, f: &mut impl FnMut(&Held)) {
        f(&self.owner);
        self.sheet.iter().for_each(f);
    }

    pub(crate) fn release(&mut self, out: &mut Vec<Held>) {
        out.push(std::mem::replace(&mut self.owner, Held::Window(0)));
        out.extend(self.sheet.take());
    }

    pub(crate) fn class<E: Engine>(&self) -> &'static ClassDef<E, DomHost<E>> {
        use crate::generated as g;
        match self.part() {
            SHEET => &g::CSSStyleSheetClass::<E>::DEF,
            LIST => &g::StyleSheetListClass::<E>::DEF,
            MEDIA => &g::MediaListClass::<E>::DEF,
            RULES => &g::CSSRuleListClass::<E>::DEF,
            k if (k - RULE) % 2 == 1 => &g::CSSStyleRuleClass::<E>::DEF,
            _ => &g::CSSRuleClass::<E>::DEF,
        }
    }
}

#[derive(Default)]
pub(crate) struct SheetsState {
    /// The sheets script disabled, or enabled when alternative, each
    /// once; some maybe freed since
    pub disabled: Vec<SideRef>,
    generations: u32,
    /// The parts of sheets no element has, by sheet and part, until freed
    pub loose: HashMap<(SideRef, u32), SideRef>,
    /// Let go of since the host last settled (`DomHost::retarget_sheets`)
    pub retarget: Vec<SideRef>,
    /// The version of the bytes handed over for each link, and the last
    /// one given
    pub links: (HashMap<LinkKey, u64>, u64),
    /// The links whose response was opaque (`DomHost::set_opaque_sheets`)
    pub opaque: HashSet<LinkKey>,
    /// The elements with a sheet, and the tree, attribute and hand-over
    /// versions they were found at
    pub list: Option<((u64, u64, u64), Vec<NodeId>)>,
}

impl<E: Engine> DomHost<E> {
    pub(crate) fn sheet_obj(&self, r: SideRef) -> &SheetObj {
        match &self.sides.get(r).data {
            SideData::Sheet(s) => s,
            _ => unreachable!("a style sheet's side object"),
        }
    }

    pub(crate) fn sheet_obj_mut(&mut self, r: SideRef) -> &mut SheetObj {
        match &mut self.sides.get_mut(r).data {
            SideData::Sheet(s) => s,
            _ => unreachable!("a style sheet's side object"),
        }
    }

    pub(crate) fn snap(&self, r: SideRef) -> &Snap {
        self.sheet_obj(r).snap.as_deref().expect("a style sheet's source")
    }

    /// Whether `el` names a style sheet now.
    pub(crate) fn has_sheet(&self, el: NodeId) -> bool {
        self.dom.in_main_tree(el)
            && match sheet_owner(&self.dom, el) {
                Some(SheetOwner::Style) => true,
                Some(SheetOwner::Link(key)) => self.css.linked.0.contains_key(&key),
                None => false,
            }
    }

    /// The `sheet` of `el`, made when it has none or the one it had
    /// stands for what it named before.
    pub(crate) fn sheet_of(&mut self, el: NodeId) -> Option<SideRef> {
        let old = self.attrs.maps.get(&(el.index(), PerElement::Sheet(0, SHEET))).copied();
        if !self.has_sheet(el) {
            old.into_iter().for_each(|r| self.detach_sheet(el, r));
            return None;
        }
        if let Some(r) = old {
            if self.still_named(el, r) {
                return Some(r);
            }
            self.detach_sheet(el, r);
        }
        let snap = self.snapshot(el)?;
        self.css.cssom.generations += 1;
        let generation = self.css.cssom.generations;
        let alternate = self.is_alternate(el);
        let r = self.element_object(el, PerElement::Sheet(0, SHEET));
        let s = self.sheet_obj_mut(r);
        (s.generation, s.snap, s.disabled, s.alternate) = (generation, Some(Box::new(snap)), alternate, alternate);
        Some(r)
    }

    /// The bytes handed over now: a link whose bytes differ from those it
    /// had gets a new version.
    pub(crate) fn note_handed_over(&mut self, new: &HashMap<LinkKey, Vec<u8>>) {
        let (versions, last) = &mut self.css.cssom.links;
        for (href, bytes) in new {
            if self.css.linked.0.get(href) != Some(bytes) {
                *last += 1;
                versions.insert(href.clone(), *last);
            }
        }
        versions.retain(|h, _| new.contains_key(h));
    }

    fn stamp(&self) -> (u64, u64) {
        (self.dom.tree_version(), self.dom.text_version())
    }

    /// Whether sheet `r` of `el`, which names a sheet, is still what `el`
    /// names.
    pub(crate) fn still_named(&mut self, el: NodeId, r: SideRef) -> bool {
        let (stamp, left) = (self.stamp(), self.dom.times_left(el));
        // a link turned alternative, or no longer so, is processed again
        if self.sheet_obj(r).alternate != self.is_alternate(el) {
            return false;
        }
        let snap = self.snap(r);
        if snap.left != left {
            return false;
        }
        if let Some((key, version)) = &snap.link {
            // read each time: an attribute change moves no version checked here
            let now = self.dom.attribute(el, atom!("href")).is_some_and(|a| a.eq_str(&key.href));
            let cors = Cors::of(self.dom.attribute(el, atom!("crossorigin")).map(crate::scripts::text).as_deref());
            return now && cors == key.cors && self.css.cssom.links.0.get(key) == Some(version);
        }
        if snap.stamp == stamp {
            return true;
        }
        let same = matches!(sheet_source(&self.dom, el), Some(SheetSource::Inline { text, .. }) if text == snap.sheet.source());
        if same {
            self.sheet_obj_mut(r).snap.as_mut().expect("a style sheet's source").stamp = stamp;
        }
        same
    }

    /// Whether `el` is a link to an alternative style sheet now.
    fn is_alternate(&self, el: NodeId) -> bool {
        self.dom.local_name(el) == Some(atom!("link")) && rel_has(&self.dom, el, "alternate")
    }

    /// What `el` names now, parsed.
    fn snapshot(&mut self, el: NodeId) -> Option<Snap> {
        let source = sheet_source(&self.dom, el)?;
        let (link, href, opaque) = match &source {
            SheetSource::Inline { .. } => (None, None, false),
            SheetSource::Link { key, .. } => {
                let resolved = crate::impls::reflect::url(self, el, atom!("href"));
                let version = self.css.cssom.links.0.get(key).copied().unwrap_or(0);
                (Some((key.clone(), version)), Some(resolved), self.css.cssom.opaque.contains(key))
            }
        };
        let (title, media) = self.title_and_media(el);
        let (left, stamp) = (self.dom.times_left(el), self.stamp());
        let sheet = self.parse_sheet_source(source)?;
        Some(Snap { sheet, link, href, title, media, opaque, left, stamp })
    }

    /// The `title`, when not empty, and `media` of `el`.
    pub(crate) fn title_and_media(&self, el: NodeId) -> (Option<DomString>, String) {
        let title = self.dom.attribute(el, atom!("title")).filter(|t| !t.is_empty()).cloned();
        (title, self.dom.attribute(el, atom!("media")).map_or_else(String::new, crate::scripts::text))
    }

    /// `source` parsed through the computed styles' sheet cache.
    fn parse_sheet_source(&mut self, source: SheetSource) -> Option<Arc<Stylesheet>> {
        use crate::computed_style::{Linked, SHEET_WEIGHT};
        let cache = self.css.sheets.get_or_insert_with(|| SheetCache::new(SHEET_WEIGHT));
        source_sheet_cached(source, Encoding::Utf8, &mut Linked(&self.css.linked.0), cache, Scope { partition: 0, site: "" })
    }

    /// Sheet `r` of `el` is no longer the element's: it and its parts
    /// are let go of, to live while script holds them.
    pub(crate) fn detach_sheet(&mut self, el: NodeId, r: SideRef) {
        let (title, media) = self.title_and_media(el);
        let snap = self.sheet_obj_mut(r).snap.as_mut().expect("a style sheet's source");
        (snap.title, snap.media) = (title, media);
        let generation = self.sheet_obj(r).generation;
        let owned = self.attrs.owned.get(&el.index()).cloned().unwrap_or_default();
        for x in owned {
            if let SideData::Sheet(s) = &self.sides.get(x).data
                && (x == r || s.key.0 == generation && s.key.0 != 0)
            {
                let key = s.key;
                self.release_owned(el, x, PerElement::Sheet(key.0, key.1));
                self.sheet_obj_mut(x).detached = true;
                self.css.cssom.retarget.push(x);
                if x != r {
                    self.add_loose(r, key.1, x);
                }
            }
        }
        if self.css.cssom.disabled.contains(&r) {
            self.css.linked.1 += 1;
        }
    }
}
