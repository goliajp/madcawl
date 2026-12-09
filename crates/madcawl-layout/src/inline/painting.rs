//! What painting reads of an inline formatting context: its text shaped as line layout shaped it, so the
//! glyphs of each text run on a line can be found from the run's node and width. Reading it changes no
//! layout result.

use std::ops::Range;
use std::sync::Arc;

use madcawl_dom::NodeId;
use madcawl_text::{FaceId, Kind as SegKind, Shaped, Shaper};

use super::collect::{self, Ifc, ItemKind};
use crate::au::Au;
use crate::cx::Cx;
use crate::{Layout, tree};

/// A text item of the context: one text node's text, and the font it is shaped in.
#[derive(Clone, Debug)]
pub struct TextItem {
    pub node: NodeId,
    pub face: FaceId,
    pub size: f32,
    /// From the top of the text's content area to its baseline, as a text run's fragment is placed by
    pub ascent: Au,
    /// The first of its segments in [`InlineText::segs`]
    pub first_seg: usize,
}

/// A segment of the context's text with no break opportunity inside.
#[derive(Clone, Debug)]
pub struct TextSeg {
    /// Its item in [`InlineText::items`]; `None` for atomic inlines and line breaks
    pub item: Option<usize>,
    pub kind: SegKind,
    pub range: Range<usize>,
    /// The advance line layout gives it; for a tab, the distance between tab stops
    pub adv: Au,
    /// A preserved tab: a text run alone, as wide as to the next tab stop on its line
    pub tab: bool,
    pub glyphs: Option<Arc<Shaped>>,
}

/// The shaped text of one inline formatting context.
#[derive(Clone, Debug, Default)]
pub struct InlineText {
    pub text: Vec<u16>,
    pub items: Vec<TextItem>,
    pub segs: Vec<TextSeg>,
}

impl InlineText {
    /// The end (exclusive) of the segments of a text run of item `item` that starts at segment `start` and
    /// is `width` wide, as line layout made the run: a preserved tab is a run alone, its advance depending
    /// on where on its line it is; otherwise the item's segments up to a tab while their advances fit.
    pub fn run_end(&self, item: usize, start: usize, width: Au) -> usize {
        let mine = |k: usize| self.segs.get(k).is_some_and(|s| s.item == Some(item));
        if mine(start) && self.segs[start].tab {
            return start + 1;
        }
        let (mut k, mut used) = (start, Au::ZERO);
        while mine(k) && !self.segs[k].tab && used + self.segs[k].adv <= width {
            // a zero-width segment after a full run starts the next one
            if self.segs[k].adv == Au::ZERO && used == width && used > Au::ZERO {
                break;
            }
            used += self.segs[k].adv;
            k += 1;
        }
        k
    }
}

impl Layout<'_> {
    /// The shaped text of the inline formatting context of block container box `root`; `None` when the box
    /// tree is not built or `root` lays out no lines.
    pub fn inline_text(&mut self, root: u32) -> Option<InlineText> {
        let st = self.state.as_ref()?;
        if root as usize >= st.tree.len()
            || !st.tree.get(root).kind.is_block_container()
            || !st.tree.has_inline_children(root)
        {
            return None;
        }
        self.with_cx(|cx| {
            let mut ifc = Ifc::default();
            collect::collect(cx, root, &mut ifc);
            let widths = vec![Au::ZERO; ifc.items.len()];
            collect::shape(cx, root, &mut ifc, &widths);
            read(cx, ifc)
        })
    }

    /// The alternative text box `b` shows when it is an image (none loads), shaped as its box is sized by;
    /// `None` when the box tree is not built or `b` shows none.
    pub fn alt_text(&mut self, b: u32) -> Option<Arc<Shaped>> {
        let st = self.state.as_ref()?;
        if b as usize >= st.tree.len()
            || !matches!(st.tree.get(b).kind, tree::Kind::Replaced { .. })
        {
            return None;
        }
        self.with_cx(|cx| crate::replaced::alt_text(cx, b))
            .flatten()
    }

    // `f` over a context reading the built box tree and the layout caches, changing no layout result
    fn with_cx<R>(&mut self, f: impl FnOnce(&mut Cx) -> R) -> Option<R> {
        let st = self.state.as_mut()?;
        let mut cx = Cx {
            dom: self.dom,
            styles: self.styles,
            tree: &st.tree,
            shaper: &mut self.shaper,
            fonts: &mut self.fonts,
            para: &mut self.para,
            cache: &mut st.cache,
            measures: &mut st.measures,
            height_readers: &st.height_readers,
            intrinsic: &mut st.intrinsic,
            icb: self.viewport,
            excl: &mut Vec::new(),
            counters: &mut crate::Counters::default(),
            reuse: self.reuse,
            scale: self.scale,
            measuring: false,
            inexact: 0,
            images: &self.images,
            insets: &mut st.insets,
        };
        Some(f(&mut cx))
    }

    /// The fonts and shaping cache layout used; painting draws the glyphs it shaped with these faces.
    pub fn shaper(&mut self) -> &mut Shaper {
        &mut self.shaper
    }
}

fn read(cx: &mut Cx, ifc: Ifc) -> InlineText {
    let mut items = Vec::new();
    let mut by_item = vec![None; ifc.items.len()];
    for (k, it) in ifc.items.iter().enumerate() {
        if it.kind != ItemKind::Text || it.b == tree::NONE {
            continue;
        }
        let f = cx.font(it.b);
        by_item[k] = Some(items.len());
        items.push(TextItem {
            node: it.node,
            face: f.face,
            size: f.size,
            ascent: f.ascent,
            first_seg: usize::MAX,
        });
    }
    let shaped = cx.para.segments();
    let mut segs = Vec::with_capacity(ifc.segs.len());
    for (k, s) in ifc.segs.iter().enumerate() {
        let item = by_item[s.item];
        if let Some(i) = item {
            items[i].first_seg = items[i].first_seg.min(k);
        }
        segs.push(TextSeg {
            item,
            kind: s.kind,
            range: s.range.clone(),
            adv: s.adv,
            tab: s.tab > Au::ZERO,
            glyphs: shaped.get(k).and_then(|p| p.shaped.clone()),
        });
    }
    InlineText {
        text: ifc.text,
        items,
        segs,
    }
}
