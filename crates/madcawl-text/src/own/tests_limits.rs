//! Shaping under text made to cost too much: long runs of ligatures.

use super::sfnt::tests::{FI, REGULAR, sample};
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

#[test]
fn a_long_run_of_ligatures_takes_linear_time() {
    // half a million ligatures: removing each component from the run as it was taken moved the rest of the
    // run every time, some 5 × 10^12 bytes, where compacting once per lookup moves 2 × 10^7
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut fonts = Fonts::new();
        fonts.add_data(sample(&REGULAR, 0));
        let glyphs = run(&mut fonts, &"fi".repeat(500_000));
        let ok = glyphs.len() == 500_000
            && glyphs.iter().all(|g| g.id == FI)
            && glyphs.iter().enumerate().all(|(k, g)| g.cluster == 2 * k as u32);
        let _ = tx.send(ok);
    });
    // far longer than the linear pass takes in a debug build, far shorter than moving terabytes
    let ok = rx.recv_timeout(Duration::from_secs(120));
    assert_eq!(ok, Ok(true));
}
