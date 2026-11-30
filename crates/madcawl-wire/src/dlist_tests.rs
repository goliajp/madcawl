use super::*;
use crate::dlist_check::{AtlasShape, ListError, Why, check};
use crate::dlist_write::Writer;

const ATLAS: AtlasShape = AtlasShape { pages: 2, side: 256 };

fn header() -> Header {
    Header { version: 1, entries: 0, body: 0, scale: 200, width: 400, height: 3000, generation: 7, canvas: [255; 4], glyphs: 0, atlas: 1 }
}

fn glyph(x: i32, y: i32) -> Glyph {
    Glyph { x, y, page: 1, ax: 10, ay: 20, w: 8, h: 12 }
}

/// A list of one of each kind, in a buffer of `room` bytes.
fn sample(room: usize) -> (Vec<u8>, Header) {
    let mut b = vec![0u8; room];
    let mut w = Writer::new(&mut b);
    let c = w.clip(0, Rect { x: 0.0, y: 0.0, w: 300.0, h: 200.0 });
    w.rect(c, Rect { x: 1.5, y: 2.0, w: 10.0, h: 4.0 }, [1, 2, 3, 4]);
    let border = Border { rect: Rect { x: 0.0, y: 0.0, w: 50.0, h: 50.0 }, widths: [1.0, 2.0, 3.0, 4.0], colors: [[9; 4]; 4], lines: [0, 1, 2, 7] };
    w.border(0, &border);
    w.run(c, [0, 0, 0, 255]);
    w.glyph(glyph(5, 6));
    w.glyph(glyph(13, 6));
    let h = w.finish(header());
    (b, h)
}

fn kinds(b: &[u8], h: &Header) -> Vec<(u16, u16)> {
    Entries::new(&b[HEADER_LEN..HEADER_LEN + h.body as usize]).map(|e| e.unwrap().1).map(|r| (r.kind, r.clip)).collect()
}

#[test]
fn a_written_list_passes_and_reads_back() {
    let (b, h) = sample(4096);
    assert_eq!((h.entries, h.glyphs, h.generation), (4, 2, 7));
    assert_eq!(check(&b, ATLAS), Ok(h));
    assert_eq!(kinds(&b, &h), [(kind::CLIP, 0), (kind::RECT, 1), (kind::BORDER, 0), (kind::GLYPHS, 1)]);
    let raws: Vec<_> = Entries::new(&b[HEADER_LEN..HEADER_LEN + h.body as usize]).map(|e| e.unwrap().1).collect();
    assert_eq!(raws[1].rect(), Rect { x: 1.5, y: 2.0, w: 10.0, h: 4.0 });
    assert_eq!(raws[1].color(), [1, 2, 3, 4]);
    assert_eq!(raws[2].border().lines, [0, 1, 2, 7]);
    let (color, n, g) = raws[3].run();
    assert_eq!((color, n), ([0, 0, 0, 255], 2));
    assert_eq!(glyph_at(g, 1), Some(glyph(13, 6)));
    assert_eq!(glyph_at(g, 2), None);
    assert_eq!(atlas_of(&b), Some(1));
}

#[test]
fn a_full_buffer_leaves_entries_out_whole_and_an_empty_run_goes() {
    let (b, h) = sample(HEADER_LEN + 8 + 16 + 8 + 20 + 30);
    assert_eq!(h.entries, 2, "the border does not fit, nor a run with a glyph");
    assert_eq!(check(&b, ATLAS), Ok(h));
    let mut b = vec![0u8; 1024];
    let mut w = Writer::new(&mut b);
    w.run(0, [0; 4]);
    w.rect(0, Rect::default(), [0; 4]);
    let h = w.finish(header());
    assert_eq!(kinds(&b, &h), [(kind::RECT, 0)]);
}

#[test]
fn unknown_kinds_and_longer_bodies_are_skipped_by_length() {
    let (mut b, h) = sample(4096);
    // an entry of kind 99 and a rect with four more bytes than this build knows
    let end = HEADER_LEN + h.body as usize;
    let extra: Vec<u8> = [&99u16.to_le_bytes()[..], &[0, 0], &3u32.to_le_bytes(), &[1, 2, 3]].concat();
    let mut rect: Vec<u8> = [&kind::RECT.to_le_bytes()[..], &[0, 0], &24u32.to_le_bytes()].concat();
    rect.extend_from_slice(&[0; 16]);
    rect.extend_from_slice(&[7; 8]);
    b[end..end + extra.len()].copy_from_slice(&extra);
    b[end + extra.len()..end + extra.len() + rect.len()].copy_from_slice(&rect);
    let h2 = Header { entries: h.entries + 2, body: h.body + (extra.len() + rect.len()) as u32, ..h };
    h2.write(&mut b);
    assert_eq!(check(&b, ATLAS), Ok(h2));
}

/// The list with the field at `at` (offset in the buffer) set to `v`.
fn with(at: usize, v: &[u8]) -> Result<Header, ListError> {
    let (mut b, _) = sample(4096);
    b[at..at + v.len()].copy_from_slice(v);
    check(&b, ATLAS)
}

#[test]
fn every_bad_header_is_refused() {
    assert_eq!(check(&[0; 10], ATLAS), Err(ListError::Short));
    assert_eq!(with(0, b"MCWS"), Err(ListError::Magic));
    assert!(matches!(with(4, &[3, 0, 2, 0]), Err(ListError::Version(_))));
    assert_eq!(with(8, &32u32.to_le_bytes()), Err(ListError::Length));
    assert_eq!(with(16, &5000u32.to_le_bytes()), Err(ListError::Body));
    assert_eq!(with(20, &10u32.to_le_bytes()), Err(ListError::Header), "scale");
    assert_eq!(with(24, &0u32.to_le_bytes()), Err(ListError::Header), "width");
    assert_eq!(with(28, &(MAX_EXTENT + 1).to_le_bytes()), Err(ListError::Header));
    assert_eq!(with(12, &(MAX_ENTRIES + 1).to_le_bytes()), Err(ListError::Header));
    assert_eq!(with(48, &2u32.to_le_bytes()), Err(ListError::Header), "a pane has two atlases");
    assert_eq!(with(12, &3u32.to_le_bytes()), Err(ListError::Counts));
    assert_eq!(with(44, &1u32.to_le_bytes()), Err(ListError::Counts));
}

#[test]
fn every_bad_entry_is_refused_with_its_offset() {
    // entry offsets in the body: clip 0, rect 24, border 52, run 112
    let (clip, rect, border, run) = (HEADER_LEN, HEADER_LEN + 24, HEADER_LEN + 52, HEADER_LEN + 112);
    let e = |at, why| Err(ListError::Entry(at, why));
    assert_eq!(with(rect + 2, &2u16.to_le_bytes()), e(24, Why::Clip), "clip 2 is not defined yet");
    assert_eq!(with(clip + 2, &1u16.to_le_bytes()), e(0, Why::Clip), "a clip inside itself");
    assert_eq!(with(rect + 8, &f32::NAN.to_le_bytes()), e(24, Why::Rect));
    assert_eq!(with(rect + 8 + 8, &(-1.0f32).to_le_bytes()), e(24, Why::Rect));
    assert_eq!(with(rect + 8, &(-5000.0f32).to_le_bytes()), e(24, Why::Rect));
    assert_eq!(with(rect + 8 + 12, &1e9f32.to_le_bytes()), e(24, Why::Rect));
    assert_eq!(with(rect + 4, &8u32.to_le_bytes()), e(24, Why::Short));
    assert_eq!(with(border + 8 + 16, &f32::INFINITY.to_le_bytes()), e(52, Why::Width));
    assert_eq!(with(border + 8 + 20, &(-1.0f32).to_le_bytes()), e(52, Why::Width));
    assert_eq!(with(border + 8 + 48, &[8]), e(52, Why::Line));
    assert_eq!(with(run + 8 + 4, &3u32.to_le_bytes()), e(112, Why::Count));
    assert_eq!(with(run + 8 + 4, &u32::MAX.to_le_bytes()), e(112, Why::Count));
    let g = run + 16;
    assert_eq!(with(g + 8, &2u16.to_le_bytes()), e(112, Why::Page), "page 2 of 2");
    assert_eq!(with(g + 10, &250u16.to_le_bytes()), e(112, Why::Page), "past the page's right edge");
    assert_eq!(with(g + 14, &0u16.to_le_bytes()), e(112, Why::Page), "no width");
    assert_eq!(with(g, &(-5000i32).to_le_bytes()), e(112, Why::Place));
    assert_eq!(with(g + 4, &8000i32.to_le_bytes()), e(112, Why::Place));
    assert_eq!(with(run + 4, &1000u32.to_le_bytes()), e(112, Why::Cut));
}

#[test]
fn the_caps_hold() {
    let mut b = vec![0u8; HEADER_LEN + (MAX_CLIPS as usize + 2) * 24];
    let mut w = Writer::new(&mut b);
    let r = Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
    let ids: Vec<u16> = (0..MAX_CLIPS + 2).map(|_| w.clip(0, r)).collect();
    assert_eq!(ids[MAX_CLIPS as usize - 1], MAX_CLIPS as u16);
    assert_eq!(ids[MAX_CLIPS as usize + 1], 0, "past the cap the parent is given back");
    let h = w.finish(header());
    assert_eq!(h.entries, MAX_CLIPS);
    assert_eq!(check(&b, ATLAS), Ok(h));
}
