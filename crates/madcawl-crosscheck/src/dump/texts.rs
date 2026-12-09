//! The fragments of a page in tree order, and what each text run holds of its paragraph's text: found as
//! painting finds a run's glyphs, by taking its node's segments while their advances fill its width. An
//! image of `auto` width showing its alternative text (none loads) is sized by that text's glyphs, so the
//! text counts as a paragraph of its own, the image box's, and is excluded as one when its faces differ.

use std::collections::HashMap;
use std::sync::Arc;

use madcawl_css::style::{Size, SizeKw, Styles};
use madcawl_layout::tree::{Kind as BoxKind, NONE as NO_BOX};
use madcawl_layout::{Au, FragKind, Fragment, InlineText, Layout, Point};
use madcawl_text::Kind as SegKind;

use super::fit::{self, Up};
use crate::model::{Kind, NONE, Para, Rec};

/// The shaped text of the page's paragraphs, and how far each text node's runs have got, to find the
/// segments each text run holds as painting does.
pub(super) struct Texts {
    // text node to its paragraph (the box its inline formatting context is of)
    para_of: HashMap<u32, u32>,
    contexts: HashMap<u32, InlineText>,
    // text node to (item, next segment)
    cursor: HashMap<u32, (usize, usize)>,
    // image element to its box and its alternative text's glyphs
    alts: HashMap<u32, (u32, Arc<madcawl_text::Shaped>)>,
}

fn context_root(tree: &madcawl_layout::BoxTree, mut b: u32) -> u32 {
    loop {
        let p = tree.get(b).parent;
        if p == NO_BOX || tree.get(p).kind != BoxKind::Inline {
            return p;
        }
        b = p;
    }
}

impl Texts {
    pub(super) fn new(layout: &mut Layout, styles: &Styles) -> Texts {
        let tree = layout.boxes();
        let mut para_of = HashMap::new();
        for b in 0..tree.len() as u32 {
            if tree.get(b).kind != BoxKind::Text {
                continue;
            }
            let root = context_root(tree, b);
            if root != NO_BOX {
                para_of.entry(tree.get(b).node.index()).or_insert(root);
            }
        }
        let mut roots: Vec<u32> = para_of.values().copied().collect();
        roots.sort_unstable();
        roots.dedup();
        let mut contexts = HashMap::new();
        for r in roots {
            if let Some(t) = layout.inline_text(r) {
                contexts.insert(r, t);
            }
        }
        let tree = layout.boxes();
        // the alternative text sizes the image's box only when its width is `auto`
        let auto = |b: u32| {
            styles
                .get(tree.get(b).node)
                .is_some_and(|s| s.boxm.width == Size::Kw(SizeKw::Auto))
        };
        let replaced: Vec<(u32, u32)> = (0..tree.len() as u32)
            .filter(|&b| matches!(tree.get(b).kind, BoxKind::Replaced { .. }) && auto(b))
            .map(|b| (b, tree.get(b).node.index()))
            .collect();
        let mut alts = HashMap::new();
        for (b, node) in replaced {
            if let Some(g) = layout.alt_text(b) {
                alts.entry(node).or_insert((b, g));
            }
        }
        Texts {
            para_of,
            contexts,
            cursor: HashMap::new(),
            alts,
        }
    }

    // every paragraph's id and glyphs: the inline formatting contexts', then the alternative texts'
    fn all_glyphs(&self) -> Vec<(u32, Vec<madcawl_text::Glyph>)> {
        let mut out: Vec<(u32, Vec<madcawl_text::Glyph>)> = self
            .contexts
            .iter()
            .map(|(&id, t)| {
                let g = t
                    .segs
                    .iter()
                    .filter_map(|s| s.glyphs.as_ref())
                    .flat_map(|s| s.glyphs.iter().copied())
                    .collect();
                (id, g)
            })
            .collect();
        out.extend(self.alts.values().map(|(b, g)| (*b, g.glyphs.to_vec())));
        out.sort_unstable_by_key(|p| p.0);
        out
    }

    // each paragraph's faces and a hash of its (face, glyph) sequence, by paragraph
    pub(super) fn paras(&self, layout: &mut Layout) -> Vec<Para> {
        let fonts = &layout.shaper().fonts;
        let mut out = Vec::new();
        for (id, glyphs) in self.all_glyphs() {
            let (mut faces, mut hash) = (Vec::<String>::new(), Fnv::new());
            for g in &glyphs {
                let name = fonts.postscript_name(g.face);
                if !faces.iter().any(|f| f == name) {
                    faces.push(name.to_owned());
                }
                hash.add(name.as_bytes());
                hash.add(&g.id.to_le_bytes());
            }
            if faces.is_empty() {
                continue;
            }
            out.push(Para {
                id,
                faces: faces.join(","),
                glyphs: hash.0,
            });
        }
        out
    }

    // each paragraph as a line: its number, its text, and its glyphs as `face:id`, the face written when
    // it changes
    pub(super) fn listing(&self, layout: &mut Layout) -> Vec<String> {
        let fonts = &layout.shaper().fonts;
        let mut ids: Vec<u32> = self.contexts.keys().copied().collect();
        ids.sort_unstable();
        let mut out = Vec::new();
        for id in ids {
            let t = &self.contexts[&id];
            let text: String = char::decode_utf16(t.text.iter().copied())
                .map(|c| c.unwrap_or('\u{fffd}'))
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect();
            let mut line = format!("{id}\t{text}\t");
            let mut last = None;
            for g in t
                .segs
                .iter()
                .filter_map(|s| s.glyphs.as_ref())
                .flat_map(|s| s.glyphs.iter())
            {
                if last != Some(g.face) {
                    line.push_str(fonts.postscript_name(g.face));
                    line.push(':');
                    last = Some(g.face);
                }
                line.push_str(&g.id.to_string());
                line.push(' ');
            }
            out.push(line);
        }
        let mut alts: Vec<&(u32, Arc<madcawl_text::Shaped>)> = self.alts.values().collect();
        alts.sort_unstable_by_key(|a| a.0);
        for (b, sh) in alts {
            let mut line = format!("{b}\t(alternative text)\t");
            let mut last = None;
            for g in sh.glyphs.iter() {
                if last != Some(g.face) {
                    line.push_str(fonts.postscript_name(g.face));
                    line.push(':');
                    last = Some(g.face);
                }
                line.push_str(&g.id.to_string());
                line.push(' ');
            }
            out.push(line);
        }
        out
    }

    // the paragraph of text node `node`, and the segments its next run of `width` takes
    fn run(&mut self, node: u32, width: Au) -> (u32, (u32, u32)) {
        let Some(&para) = self.para_of.get(&node) else {
            return (NONE, (0, 0));
        };
        let Some(t) = self.contexts.get(&para) else {
            return (para, (0, 0));
        };
        let Some((item, mut k)) = self.cursor.get(&node).copied().or_else(|| {
            let i = t.items.iter().position(|it| it.node.index() == node)?;
            Some((i, t.items[i].first_seg))
        }) else {
            return (para, (0, 0));
        };
        let mine = |k: usize| t.segs.get(k).is_some_and(|s| s.item == Some(item));
        // as painting does: a later run starts where a line did, past spaces hung at the last line's end
        if k != t.items[item].first_seg {
            while mine(k) && t.segs[k].kind == SegKind::Space {
                k += 1;
            }
        }
        let start = k;
        let k = t.run_end(item, k, width);
        self.cursor.insert(node, (item, k));
        (para, (start as u32, (k - start) as u32))
    }
}

struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn add(&mut self, b: &[u8]) {
        for &x in b {
            self.0 ^= u64::from(x);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// Where a fragment is walked: its offset on the page, its depth, and what it takes from its parent.
pub(super) struct At {
    pub at: Point,
    pub depth: u16,
    pub up: Up,
}

// `frag` (at `w.at` on the page) and the fragments below it into `out`, parents first; the paragraph of the
// first text run met, which a line box takes as its own
pub(super) fn walk(
    frag: &Arc<Fragment>,
    w: At,
    styles: &Styles,
    texts: &mut Texts,
    out: &mut Vec<Rec>,
) -> u32 {
    let At { at, depth, up } = w;
    let kind = match frag.kind {
        FragKind::Box => Kind::Box,
        FragKind::Line => Kind::Line,
        FragKind::Text => Kind::Text,
    };
    let node = frag.node.map_or(NONE, |n| n.index());
    let (mut para, segs) = if kind == Kind::Text && node != NONE {
        texts.run(node, frag.size.w)
    } else {
        (NONE, (0, 0))
    };
    // an image's alternative text is a paragraph of its own, not its line's
    let alt = match texts.alts.get(&node) {
        Some(&(b, _)) if kind == Kind::Box => b,
        _ => NONE,
    };
    let (fit, up) = fit::of(styles, frag.node, kind, up);
    let at_rec = out.len();
    out.push(Rec {
        kind,
        depth,
        node,
        para: if alt != NONE { alt } else { para },
        segs,
        rect: [at.x.px(), at.y.px(), frag.size.w.px(), frag.size.h.px()],
        fit,
    });
    for c in frag.children.iter() {
        let w = At {
            at: at + c.offset,
            depth: depth.saturating_add(1),
            up,
        };
        let p = walk(&c.frag, w, styles, texts, out);
        if para == NONE {
            para = p;
        }
    }
    if kind == Kind::Line {
        out[at_rec].para = para;
    }
    para
}
