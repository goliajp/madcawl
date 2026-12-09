//! A page's dump reduced to hashes, so that dumps of the same build made on two machines can be compared
//! by their lines alone: the box list, the glyph identity of the paragraphs, the painted bitmap, the text
//! coverage, and the glyph ink and non-text boxes, each as a 64-bit FNV-1a hash.

use crate::model::{IRect, Kind, Page};

struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn add(&mut self, b: &[u8]) -> &mut Fnv {
        for &x in b {
            self.0 ^= u64::from(x);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
        self
    }
    fn u32(&mut self, v: u32) -> &mut Fnv {
        self.add(&v.to_le_bytes())
    }
    fn rects(&mut self, rs: &[IRect]) -> &mut Fnv {
        self.u32(rs.len() as u32);
        for r in rs {
            for v in [r.x0, r.y0, r.x1, r.y1] {
                self.u32(v as u32);
            }
        }
        self
    }
}

/// The hashes of one page's dump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digest {
    /// The page height and every fragment: kind, depth, node, paragraph, segments, rectangle (bits)
    pub boxes: u64,
    /// Each paragraph's faces and glyph sequence hash
    pub glyphs: u64,
    /// The bitmap's size and bytes
    pub bitmap: u64,
    /// The coverage image's size and bytes
    pub text: u64,
    /// The glyph ink boxes and the non-text boxes
    pub shapes: u64,
}

impl Digest {
    pub fn of(p: &Page) -> Digest {
        let mut boxes = Fnv::new();
        boxes.u32(p.scale.to_bits()).u32(p.height.to_bits());
        boxes.u32(p.recs.len() as u32);
        for r in &p.recs {
            let kind = match r.kind {
                Kind::Box => 0,
                Kind::Line => 1,
                Kind::Text => 2,
            };
            boxes.add(&[kind]).add(&r.depth.to_le_bytes());
            boxes.u32(r.node).u32(r.para).u32(r.segs.0).u32(r.segs.1);
            for v in r.rect {
                boxes.u32(v.to_bits());
            }
        }
        let mut glyphs = Fnv::new();
        glyphs.u32(p.paras.len() as u32);
        for q in &p.paras {
            glyphs
                .u32(q.id)
                .u32(q.faces.len() as u32)
                .add(q.faces.as_bytes());
            glyphs.add(&q.glyphs.to_le_bytes());
        }
        let mut bitmap = Fnv::new();
        bitmap
            .u32(p.width_px as u32)
            .u32(p.height_px as u32)
            .add(&p.bitmap);
        let mut text = Fnv::new();
        text.u32(p.width_px as u32)
            .u32(p.height_px as u32)
            .add(&p.text);
        let mut shapes = Fnv::new();
        shapes.rects(&p.ink).rects(&p.nontext);
        Digest {
            boxes: boxes.0,
            glyphs: glyphs.0,
            bitmap: bitmap.0,
            text: text.0,
            shapes: shapes.0,
        }
    }
}

/// A page's line: its path, then its bitmap size and the five hashes, or `error` and why.
pub fn line(path: &str, p: &Page) -> String {
    let path = path.replace(['\t', '\n'], " ");
    if let Some(e) = &p.error {
        return format!("{path}\terror\t{}", e.replace(['\t', '\n'], " "));
    }
    let d = Digest::of(p);
    format!(
        "{path}\t{}x{}\t{:016x}\t{:016x}\t{:016x}\t{:016x}\t{:016x}",
        p.width_px, p.height_px, d.boxes, d.glyphs, d.bitmap, d.text, d.shapes
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{NONE, Rec};

    fn page() -> Page {
        Page {
            scale: 1.0,
            height: 20.0,
            recs: vec![Rec {
                kind: Kind::Box,
                depth: 0,
                node: 1,
                para: NONE,
                segs: (0, 0),
                rect: [0.0, 0.0, 10.0, 20.0],
                fit: 0,
            }],
            width_px: 1,
            height_px: 1,
            bitmap: vec![1, 2, 3, 255],
            text: vec![0],
            ..Page::default()
        }
    }

    #[test]
    fn each_part_moves_its_own_hash() {
        let a = Digest::of(&page());
        let mut p = page();
        p.recs[0].rect[2] = 10.5;
        let b = Digest::of(&p);
        assert_ne!(a.boxes, b.boxes);
        assert_eq!((a.bitmap, a.text, a.glyphs), (b.bitmap, b.text, b.glyphs));
        let mut p = page();
        p.bitmap[1] = 3;
        let c = Digest::of(&p);
        assert_ne!(a.bitmap, c.bitmap);
        assert_eq!(a.boxes, c.boxes);
        // the parts in the order boxes, glyphs, bitmap, text, shapes: only part `k` moves
        let only = |p: &Page, k: usize| {
            let parts = |d: Digest| [d.boxes, d.glyphs, d.bitmap, d.text, d.shapes];
            let (before, after) = (parts(a), parts(Digest::of(p)));
            let changed: Vec<usize> = (0..5).filter(|&j| before[j] != after[j]).collect();
            assert_eq!(changed, [k]);
        };
        let mut p = page();
        p.paras.push(crate::model::Para {
            id: 3,
            faces: "Times-Roman".into(),
            glyphs: 7,
        });
        only(&p, 1);
        let mut p = page();
        p.text[0] = 9;
        only(&p, 3);
        let mut p = page();
        p.ink.push(IRect {
            x0: 0,
            y0: 0,
            x1: 1,
            y1: 1,
        });
        only(&p, 4);
        let mut p = page();
        p.nontext.push(IRect {
            x0: 0,
            y0: 0,
            x1: 1,
            y1: 1,
        });
        only(&p, 4);
    }

    #[test]
    fn the_text_hash_holds_the_image_size() {
        let mut p = page();
        (p.width_px, p.height_px, p.bitmap, p.text) = (2, 2, vec![0; 16], vec![0; 4]);
        let mut q = p.clone();
        (q.width_px, q.height_px) = (4, 1);
        assert_ne!(Digest::of(&p).text, Digest::of(&q).text);
    }

    #[test]
    fn an_error_is_written_as_such() {
        let p = Page {
            error: Some("no\tsuch".into()),
            ..Page::default()
        };
        assert_eq!(line("a\tb", &p), "a b\terror\tno such");
    }
}
