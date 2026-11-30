//! The parts of a style sheet (`sheets.rs`): its media list, its rule
//! list and its rules, one object each while the sheet is its
//! element's; a sheet no element has makes its parts loose, holding the
//! sheet, and finds them again while they live. Also the document's
//! sheet list and the sheets script disabled.

use madcawl_css::{Rule, Stylesheet};
use madcawl_dom::NodeId;
use madcawl_js::Engine;
use madcawl_str::{DomString, atom};

use crate::attr::PerElement;
use crate::event::Target;
use crate::host::DomHost;
use crate::sheets::{RULE, SHEET, SheetObj};
use crate::side::{SideData, SideRef};

impl<E: Engine> DomHost<E> {
    /// Part `part` of sheet `sheet`.
    pub(crate) fn sheet_part(&mut self, sheet: SideRef, part: u32) -> SideRef {
        let s = self.sheet_obj(sheet);
        let generation = s.generation;
        if let Some(el) = s.node().filter(|_| !s.detached) {
            let kind = PerElement::Sheet(generation, part);
            let fresh = !self.attrs.maps.contains_key(&(el.index(), kind));
            let r = self.element_object(el, kind);
            if fresh {
                let held = self.hold_target(Target::Side(sheet));
                self.sheet_obj_mut(r).sheet = Some(held);
            }
            return r;
        }
        let found = self.css.cssom.loose.get(&(sheet, part)).copied().filter(|&r| self.is_part(r, sheet, part));
        if let Some(r) = found {
            return r;
        }
        let held = self.hold_target(Target::Side(sheet));
        let r = self.sides.add(SideData::Sheet(Box::new(SheetObj::new(held, generation, part))));
        self.add_loose(sheet, part, r);
        r
    }

    /// Lists `r` as loose part `part` of `sheet`.
    pub(crate) fn add_loose(&mut self, sheet: SideRef, part: u32, r: SideRef) {
        self.css.cssom.loose.insert((sheet, part), r);
    }

    /// `r`, being freed, is no loose part any more.
    pub(crate) fn forget_loose(&mut self, r: SideRef) {
        let SideData::Sheet(s) = &self.sides.get(r).data else { return };
        let (part, sheet) = (s.part(), s.sheet.as_ref().or(Some(&s.owner)).map(crate::event::Held::target));
        if let Some(crate::event::Target::Side(sheet)) = sheet
            && self.css.cssom.loose.get(&(sheet, part)) == Some(&r)
        {
            self.css.cssom.loose.remove(&(sheet, part));
        }
    }

    /// The sheets and parts let go of since the host last settled keep
    /// their sheet's wrapper, a part, or nothing, a sheet: not the
    /// element's.
    pub(crate) fn retarget_sheets(&mut self, e: &mut E) {
        for r in std::mem::take(&mut self.css.cssom.retarget) {
            if self.sides.of(r.host_ref()).is_none() {
                continue;
            }
            if let Some(w) = self.live_side_wrapper(e, r) {
                self.keep_target(e, r, w.get());
                e.release(w);
            }
        }
    }

    /// How many loose parts are listed, freed ones too: what a soak
    /// checks stays bounded.
    pub fn loose_sheet_parts(&self) -> usize {
        self.css.cssom.loose.len()
    }

    /// Whether `r` is a live part `part` of `sheet`.
    fn is_part(&self, r: SideRef, sheet: SideRef, part: u32) -> bool {
        let sides = &self.sides;
        let found = sides.of(r.host_ref()).is_some_and(|r| matches!(&sides.get(r).data, SideData::Sheet(s) if s.part() == part));
        found && self.part_sheet(r) == sheet
    }

    /// The sheet part `r` belongs to.
    pub(crate) fn part_sheet(&self, r: SideRef) -> SideRef {
        let s = self.sheet_obj(r);
        match (&s.sheet, &s.owner) {
            (Some(crate::event::Held::Side(x)), _) | (None, crate::event::Held::Side(x)) => *x,
            _ => unreachable!("a sheet part's sheet"),
        }
    }

    /// The `document.styleSheets` of `doc`.
    pub(crate) fn sheet_list(&mut self, doc: NodeId) -> SideRef {
        self.element_object(doc, PerElement::Sheet(0, crate::sheets::LIST))
    }

    /// Rule `index` of sheet `sheet`, when it has one there.
    pub(crate) fn rule_of(&mut self, sheet: SideRef, index: u32) -> Option<SideRef> {
        let style = matches!(self.snap(sheet).sheet.rules().get(index as usize)?, Rule::Style(_));
        let part = index.checked_mul(2).and_then(|k| k.checked_add(RULE + u32::from(style)))?;
        Some(self.sheet_part(sheet, part))
    }

    /// What `f` reads of rule `r` of its sheet.
    pub(crate) fn with_rule<R>(&self, r: SideRef, f: impl FnOnce(&Stylesheet, &Rule) -> R) -> R {
        let index = (self.sheet_obj(r).part() - RULE) / 2;
        let sheet = &self.snap(self.part_sheet(r)).sheet;
        f(sheet, &sheet.rules()[index as usize])
    }

    /// The elements with a style sheet, in tree order, found again only
    /// after the tree, an attribute or the linked sheets changed.
    pub(crate) fn sheet_nodes(&mut self) -> &[NodeId] {
        let at = (self.dom.tree_version(), self.dom.attribute_version(), self.css.linked.1);
        if self.css.cssom.list.as_ref().is_none_or(|(v, _)| *v != at) {
            let dom = &self.dom;
            let found = dom
                .descendants(dom.document())
                .filter(|&n| matches!(dom.local_name(n), Some(l) if l == atom!("style") || l == atom!("link")) && self.has_sheet(n))
                .collect();
            self.css.cssom.list = Some((at, found));
        }
        &self.css.cssom.list.as_ref().expect("found just now").1
    }

    /// Sets the disabled flag of sheet `r`; a change to an element's
    /// sheet restyles.
    pub(crate) fn set_sheet_disabled(&mut self, r: SideRef, on: bool) {
        let s = self.sheet_obj_mut(r);
        if s.disabled == on {
            return;
        }
        s.disabled = on;
        let (detached, flipped) = (s.detached, on != s.alternate);
        self.prune_disabled();
        let list = &mut self.css.cssom.disabled;
        list.retain(|&x| x != r);
        if flipped {
            list.push(r);
        }
        if !detached {
            // the cascade runs again, as when the linked sheets change
            self.css.linked.1 += 1;
        }
    }

    /// Forgets the disabled sheets freed since.
    fn prune_disabled(&mut self) {
        let sides = &self.sides;
        let live = |r: &SideRef| {
            sides.of(r.host_ref()).is_some_and(|r| matches!(&sides.get(r).data, SideData::Sheet(s) if s.part() == SHEET && s.disabled != s.alternate))
        };
        self.css.cssom.disabled.retain(live);
    }

    /// How many sheets the list of disabled ones holds, freed ones too:
    /// what a soak checks stays bounded.
    pub fn disabled_sheets_listed(&self) -> usize {
        self.css.cssom.disabled.len()
    }

    /// The elements whose sheet script disabled, or enabled when
    /// alternative: a sheet freed since is
    /// forgotten, one that no longer stands for what its element names
    /// let go of, so the element's new sheet applies.
    pub(crate) fn disabled_sheet_nodes(&mut self) -> Vec<NodeId> {
        self.prune_disabled();
        let mut out = Vec::new();
        for r in self.css.cssom.disabled.clone() {
            let s = self.sheet_obj(r);
            let Some(el) = s.node().filter(|_| !s.detached) else { continue };
            if self.has_sheet(el) && self.still_named(el, r) {
                out.push(el);
            } else {
                self.detach_sheet(el, r);
            }
        }
        out
    }

    /// The title of sheet `r`: its element's while the sheet is its.
    pub(crate) fn sheet_title(&mut self, r: SideRef) -> Option<DomString> {
        match self.live_owner(r) {
            Some(el) => self.dom.attribute(el, atom!("title")).filter(|t| !t.is_empty()).cloned(),
            None => self.snap(r).title.clone(),
        }
    }

    /// The media text of sheet `r`: its element's while the sheet is its.
    pub(crate) fn sheet_media(&mut self, r: SideRef) -> String {
        match self.live_owner(r) {
            Some(el) => self.dom.attribute(el, atom!("media")).map_or_else(String::new, crate::scripts::text),
            None => self.snap(r).media.clone(),
        }
    }

    /// The element of sheet `r` while its sheet is `r`.
    fn live_owner(&mut self, r: SideRef) -> Option<NodeId> {
        let s = self.sheet_obj(r);
        let el = s.node().filter(|_| !s.detached)?;
        (self.sheet_of(el) == Some(r)).then_some(el)
    }
}
