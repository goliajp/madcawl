//! Shaping under fonts and text made to cost too much: long runs of ligatures, lookups whose counts and
//! shared offsets multiply the work per glyph, and lookup flags that are not read.

use super::sfnt::build::{layout, liga, u16s};
use super::sfnt::tests::{A, F, FI, I, REGULAR, Sample, V, sample};
use super::{Fonts, Scratch, shape};
use crate::face::FaceId;
use crate::shape::{Glyph, RunSpec};
use std::sync::mpsc;
use std::time::Duration;

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn run(fonts: &mut Fonts, text: &str) -> Vec<Glyph> {
    let spec = RunSpec {
        face: FaceId(0),
        size: 20.0,
        rtl: false,
        features: 0,
        base: 0,
    };
    let mut out = Vec::new();
    shape(fonts, &spec, &units(text), &mut Scratch::default(), &mut out);
    out
}

fn with_tables(tables: &[(&[u8; 4], &[u8])]) -> Fonts {
    let mut fonts = Fonts::new();
    let s = Sample { tables, ..REGULAR };
    assert_eq!(fonts.add_data(sample(&s, 0)), 1);
    fonts
}

/// A `GSUB` or `GPOS` table whose one feature (under `latn` for `liga`, else `DFLT`) lists `lookups` lookups
/// that are all one lookup table of `kind` and `flag`, whose `subtables` subtables are all `sub`.
fn shared_layout(feature: &[u8; 4], kind: u16, lookups: u16, subtables: u16, sub: &[u8]) -> Vec<u8> {
    let script = if feature == b"liga" { b"latn" } else { b"DFLT" };
    let lookup_list = 42 + 2 * lookups;
    let mut t = Vec::new();
    u16s(&mut t, &[1, 0, 10, 30, lookup_list]);
    u16s(&mut t, &[1]);
    t.extend_from_slice(script);
    u16s(&mut t, &[8, 4, 0, 0, 0xFFFF, 1, 0]);
    u16s(&mut t, &[1]);
    t.extend_from_slice(feature);
    u16s(&mut t, &[8, 0, lookups]);
    u16s(&mut t, &(0..lookups).collect::<Vec<_>>());
    u16s(&mut t, &[lookups]);
    u16s(&mut t, &vec![2 + 2 * lookups; lookups as usize]);
    u16s(&mut t, &[kind, 0, subtables]);
    u16s(&mut t, &vec![6 + 2 * subtables; subtables as usize]);
    t.extend_from_slice(sub);
    t
}

#[test]
fn a_long_run_of_ligatures_takes_linear_time() {
    // half a million ligatures: removing each component from the run as it was taken moved the rest of the
    // run every time, some 5 × 10^12 bytes, where compacting once per lookup moves 2 × 10^7
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut fonts = with_tables(&[]);
        let glyphs = run(&mut fonts, &"fi".repeat(500_000));
        let ok = glyphs.len() == 500_000
            && glyphs.iter().all(|g| g.id == FI)
            && glyphs.iter().enumerate().all(|(k, g)| g.cluster == 2 * k as u32)
            && fonts.layout_exhausted() == 0;
        let _ = tx.send(ok);
    });
    // far longer than the linear pass takes in a debug build, far shorter than moving terabytes
    let ok = rx.recv_timeout(Duration::from_secs(120));
    assert_eq!(ok, Ok(true));
}

#[test]
fn shared_ligature_subtables_stop_at_the_work_limit() {
    // 256 lookups × 30000 subtables × 30000 ligatures, all one: some 10^11 tries per glyph without a limit
    let n = 30_000u16;
    let mut sub = Vec::new();
    u16s(&mut sub, &[1, 16 + 2 * n, 1, 8, n]);
    u16s(&mut sub, &vec![2 + 2 * n; n as usize]);
    // the ligature f A, which "ffff" never spells
    u16s(&mut sub, &[FI, 2, A]);
    u16s(&mut sub, &[1, 1, F]);
    let gsub = shared_layout(b"liga", 4, 256, n, &sub);
    let mut fonts = with_tables(&[(b"GSUB", &gsub)]);
    let glyphs = run(&mut fonts, "ffff");
    assert_eq!(glyphs.iter().map(|g| g.id).collect::<Vec<_>>(), [F; 4]);
    assert_eq!(fonts.layout_exhausted(), 1);
    // the limit is per run: the next run starts afresh
    run(&mut fonts, "ffff");
    assert_eq!(fonts.layout_exhausted(), 2);
}

#[test]
fn shared_pair_subtables_stop_at_the_work_limit() {
    // 256 lookups × 30000 subtables, all one pair set for A V: 7.7 × 10^6 subtables per glyph of "AAAA…"
    let n = 30_000u16;
    let mut sub = Vec::new();
    u16s(&mut sub, &[1, 18, 4, 0, 1, 12]);
    u16s(&mut sub, &[1, V, (-80i16) as u16]);
    u16s(&mut sub, &[1, 1, A]);
    let gpos = shared_layout(b"kern", 2, 256, n, &sub);
    let mut fonts = with_tables(&[(b"GPOS", &gpos)]);
    let glyphs = run(&mut fonts, &"A".repeat(64));
    assert_eq!(glyphs.len(), 64);
    assert_eq!(fonts.layout_exhausted(), 1);
    // a run the limit is not reached in is kerned
    let mut fonts = with_tables(&[(b"GPOS", &shared_layout(b"kern", 2, 1, 1, &sub))]);
    let glyphs = run(&mut fonts, "AV");
    assert_eq!(glyphs[0].advance, ((600 - 80) as f64 * (20.0 / 1000.0)) as f32);
    assert_eq!(fonts.layout_exhausted(), 0);
}

#[test]
fn lookups_asking_for_unread_mark_flags_are_counted() {
    for (flag, counted) in [(0, 0), (0x10, 1), (0x0300, 1), (8, 0)] {
        let gsub = layout(b"latn", b"liga", 4, flag, &[liga(&[(&[F, I], FI)])], None);
        let mut fonts = with_tables(&[(b"GSUB", &gsub)]);
        let glyphs = run(&mut fonts, "fi");
        assert_eq!(glyphs.iter().map(|g| g.id).collect::<Vec<_>>(), [FI]);
        assert_eq!(fonts.marks_unread(), counted, "flag {flag:#x}");
    }
}
