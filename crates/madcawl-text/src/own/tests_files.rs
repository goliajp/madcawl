//! Reading the font files a Mac has: every face must read without a panic and give names, metrics and
//! outlines that hold together.

use super::Fonts;
use super::sfnt::tests::Path;
use crate::face::FaceId;
use std::path::Path as FsPath;

/// The fonts of a stock macOS installation that these tests read.
pub(crate) const DIRS: [&str; 2] = [
    "/System/Library/Fonts",
    "/System/Library/Fonts/Supplemental",
];

#[cfg(target_os = "macos")]
#[test]
fn every_system_font_reads() {
    let mut fonts = Fonts::new();
    let mut files = 0;
    for d in DIRS {
        for e in std::fs::read_dir(d).expect("system font directory") {
            let p = e.expect("entry").path();
            if p.is_file() {
                files += 1;
                fonts.add_file(&p).expect("readable font file");
            }
        }
    }
    let n = fonts.face_count();
    let (mut cff, mut outlined, mut no_cmap) = (0, 0, 0);
    for k in 0..n {
        let id = FaceId(k as u32);
        let f = fonts.face(id).expect("face");
        assert!(
            !fonts.family_name(id).is_empty(),
            "face {k} has no family name"
        );
        let m = fonts.metrics(id);
        assert!(
            m.ascent > 0.0 && m.units_per_em >= 16,
            "{}: {m:?}",
            fonts.postscript_name(id)
        );
        cff += usize::from(f.tables.cff.is_some());
        no_cmap += usize::from(f.glyph('A' as u32) == 0 && f.glyph(0x3042) == 0);
        let g = f.glyph('A' as u32);
        let mut p = Path::default();
        if g != 0 && f.tables.glyf.is_some() && fonts.outline(id, g, &mut p) {
            assert!(
                p.0.first().is_some_and(|s| s.starts_with('M')),
                "{}",
                fonts.postscript_name(id)
            );
            outlined += 1;
        }
    }
    println!(
        "system fonts: {files} files, {n} faces, {cff} with CFF outlines, {outlined} drew A from glyf, \
         {no_cmap} map neither A nor U+3042"
    );
    assert!(files > 100 && n > files, "{files} files, {n} faces");
}

#[cfg(target_os = "macos")]
#[test]
fn selects_and_shapes_a_system_family() {
    let mut fonts = Fonts::new();
    let dir = FsPath::new("/System/Library/Fonts/Supplemental");
    for f in [
        "Arial.ttf",
        "Arial Bold.ttf",
        "Arial Italic.ttf",
        "Arial Bold Italic.ttf",
        "Georgia.ttf",
    ] {
        assert_eq!(fonts.add_file(&dir.join(f)).expect("font"), 1, "{f}");
    }
    fonts.set_generic("serif", "Georgia");
    let ps = |fonts: &mut Fonts, fam: &str, w: f32, i: bool| {
        let f = fonts.select(&[fam], w, i);
        fonts.postscript_name(f).to_owned()
    };
    assert_eq!(ps(&mut fonts, "arial", 400.0, false), "ArialMT");
    assert_eq!(ps(&mut fonts, "Arial", 700.0, false), "Arial-BoldMT");
    assert_eq!(ps(&mut fonts, "Arial", 400.0, true), "Arial-ItalicMT");
    assert_eq!(ps(&mut fonts, "Arial", 800.0, true), "Arial-BoldItalicMT");
    assert_eq!(ps(&mut fonts, "serif", 700.0, false), "Georgia");
}
