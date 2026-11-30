//! The display list target: a mutated list buffer is checked as it is
//! and again with its header's counts made to match its entries, so the
//! mutations reach the entry checks too. A list that passes is then
//! turned into the compositor's instances for a few views, which must
//! not panic either, and so is the list as it is, check or not: a host
//! that skipped the check only draws less. The steps are the most
//! entries, glyphs and dash segments one frame looked at; borders make
//! segments only where the view sees them and a frame makes at most
//! `MAX_DASHES`, so they stay under the harness's base plus its share
//! per byte. The check itself is one pass over the list.

use madcawl_compositor::{Builder, View};
use madcawl_wire::dlist::{self, Border, Entries, Glyph, HEADER_LEN, Header, Rect};
use madcawl_wire::dlist_check::{AtlasShape, check};
use madcawl_wire::dlist_write::Writer;

use crate::targets::Out;
use crate::wpt::Feed;

const ATLAS: AtlasShape = AtlasShape { pages: 3, side: 256 };

pub const PIECES: &[&[u8]] = &[
    b"\x00\x00\x00\x00",
    b"\xff\xff\xff\xff",
    b"\x00\x00\xc0\x7f",
    b"\x00\x00\x80\x7f",
    b"\x00\x00\x80\xff",
    b"\x01\x00",
    b"\x02\x00",
    b"\x03\x00",
    b"\x04\x00",
    b"\x00\x00\x80\x4b",
    b"\x14\x00\x00\x00",
];

fn header() -> Header {
    Header { version: 1, entries: 0, body: 0, scale: 200, width: 640, height: 4000, generation: 1, canvas: [255; 4], glyphs: 0, atlas: 0 }
}

/// Lists of every kind, line style and clip depth.
pub fn corpus() -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for n in [1usize, 3, 12] {
        let mut b = vec![0u8; 1 << 14];
        let mut w = Writer::new(&mut b);
        let mut clip = 0;
        for i in 0..n {
            let f = i as f32;
            clip = w.clip(clip, Rect { x: f, y: f, w: 600.0 - f, h: 3000.0 });
            w.rect(clip, Rect { x: 4.0 * f, y: 10.0 * f, w: 30.0, h: 0.5 + f }, [i as u8, 20, 30, 200]);
            let lines = [(i % 8) as u8, ((i + 1) % 8) as u8, ((i + 2) % 8) as u8, ((i + 3) % 8) as u8];
            let border = Border { rect: Rect { x: 2.0, y: 50.0 * f, w: 90.0, h: 40.0 }, widths: [1.0, 2.5, 6.0, 0.0], colors: [[200, 0, 0, 255]; 4], lines };
            w.border(clip, &border);
            w.run(clip, [0, 0, 0, 255]);
            for k in 0..i as i32 + 1 {
                w.glyph(Glyph { x: 10 * k, y: 20 * i as i32, page: (k % 3) as u16, ax: 7 * k as u16, ay: 3, w: 9, h: 14 });
            }
        }
        let h = w.finish(header());
        b.truncate(HEADER_LEN + h.body as usize);
        out.push(b);
    }
    out
}

/// `b` with its header's body length and counts set to what is there.
fn repaired(b: &[u8]) -> Option<Vec<u8>> {
    let mut b = b.to_vec();
    if b.len() < HEADER_LEN {
        return None;
    }
    let body = &b[HEADER_LEN..];
    let (mut entries, mut glyphs) = (0u32, 0u32);
    for e in Entries::new(body) {
        let Ok((_, raw)) = e else { break };
        entries = entries.wrapping_add(1);
        if raw.kind == dlist::kind::GLYPHS && raw.body.len() >= 8 {
            glyphs = glyphs.wrapping_add(raw.run().1);
        }
    }
    let len = (b.len() - HEADER_LEN) as u32;
    b[12..16].copy_from_slice(&entries.to_le_bytes());
    b[16..20].copy_from_slice(&len.to_le_bytes());
    b[44..48].copy_from_slice(&glyphs.to_le_bytes());
    Some(b)
}

const VIEWS: [(i32, i32); 3] = [(0, 0), (0, 1500), (-30, 3990)];

pub fn check_list(input: &[u8], _: Feed) -> Out {
    let mut flat = Vec::new();
    let mut builder = Builder::default();
    let mut steps = 0u64;
    let view = |(x, y): (i32, i32)| View { scroll_x: x, scroll_y: y, width: 640, height: 480 };
    for b in std::iter::once(input.to_vec()).chain(repaired(input)) {
        let r = check(&b, ATLAS);
        flat.extend_from_slice(format!("{r:?};").as_bytes());
        let Ok(head) = r else {
            if b.len() >= HEADER_LEN {
                let unchecked = Header { body: (b.len() - HEADER_LEN) as u32, ..header() };
                steps = steps.max(builder.instances_of(&b, &unchecked, view(VIEWS[0])).steps);
            }
            continue;
        };
        for v in VIEWS {
            let built = builder.instances_of(&b, &head, view(v));
            steps = steps.max(built.steps);
            flat.extend_from_slice(format!("{};", built.instances).as_bytes());
        }
    }
    Out { flat, steps, audit: None }
}
