//! The faces read from font files (`own`) next to CoreText's for the same files, every face of the fonts a
//! stock macOS has: metrics, sized extents, glyphs and advances. Differences with a known cause are counted
//! by cause and printed; any other difference fails.

use crate::ct;
use crate::own;
use crate::{FaceId, Metrics};

const TEXT: &str = "Hamburgefonstiv AVWATo fi ffl 0123 äöüß ΩЖ 日本";
const SIZE: f32 = 16.0;
const FIELDS: [&str; 7] = [
    "ascent",
    "descent",
    "leading",
    "x_height",
    "cap_height",
    "ul_pos",
    "ul_thick",
];
const CAUSES: [&str; 5] = [
    "unexplained",
    "CFF outlines",
    "no x/o or H/O",
    "no post values",
    "USE_TYPO_METRICS",
];

fn fields(m: &Metrics) -> [f32; 7] {
    [
        m.ascent,
        m.descent,
        m.leading,
        m.x_height,
        m.cap_height,
        m.underline_position,
        m.underline_thickness,
    ]
}

#[test]
fn own_metrics_glyphs_and_advances_match_core_text() {
    let mut mine = own::Fonts::new();
    // the first directory holds the others
    mine.add_dir(std::path::Path::new(own::tests_files::DIRS[0]))
        .expect("font directory");
    let mut theirs = ct::Fonts::new();
    let text: Vec<u16> = TEXT.encode_utf16().collect();
    let (mut faces, mut glyph_faces, mut extent_faces, mut advance_max) = (0, 0, 0, 0.0f64);
    // per field and cause: faces that differ, and the largest difference
    let mut causes = [[(0usize, 0.0f32); 5]; 7];
    let (mut g1, mut g2, mut a1, mut a2) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in 0..mine.face_count() {
        let id = FaceId(k as u32);
        let ps = mine.postscript_name(id).to_owned();
        // hidden system faces are not found by name; a colour bitmap font CoreText scales by its strikes,
        // which are not read here
        if ps.is_empty() || ps.starts_with('.') || ps == "AppleColorEmoji" {
            continue;
        }
        let Some(cid) = theirs.named(&ps) else {
            continue;
        };
        if theirs.postscript_name(cid) != ps {
            continue;
        }
        faces += 1;
        let (m, c) = (mine.metrics(id), theirs.metrics(cid));
        assert_eq!(m.units_per_em, c.units_per_em, "{ps}");
        for (field, (a, b)) in fields(&m).into_iter().zip(fields(&c)).enumerate() {
            if a == b {
                continue;
            }
            let cause = cause(&mine, id, field, (a - b).abs());
            let slot = &mut causes[field][cause];
            slot.0 += 1;
            slot.1 = slot.1.max((a - b).abs());
            if cause == 0 {
                println!("{ps}: {} own {a} ct {b}", FIELDS[field]);
            }
        }
        if m.ascent == c.ascent && m.descent == c.descent {
            for size in [13.0, 16.0, 17.5] {
                let (e1, e2) = (mine.sized_extent(id, size), theirs.sized_extent(cid, size));
                if e1 != e2 {
                    extent_faces += 1;
                    println!("{ps}: extent at {size} own {e1:?} ct {e2:?}");
                }
            }
        }
        mine.nominal_glyphs(id, SIZE, &text, &mut g1, &mut a1);
        theirs.nominal_glyphs(cid, SIZE, &text, &mut g2, &mut a2);
        if g1 != g2 {
            glyph_faces += 1;
            println!("{ps}: glyphs own {g1:?} ct {g2:?}");
            continue;
        }
        for (x, y) in a1.iter().zip(&a2) {
            advance_max = advance_max.max((x - y).abs());
        }
    }
    println!("compared {faces} faces");
    for (name, per) in FIELDS.iter().zip(causes) {
        let line: Vec<String> = CAUSES
            .iter()
            .zip(per)
            .filter(|(_, (n, _))| *n > 0)
            .map(|(c, (n, max))| format!("{c} {n} (largest {max} em)"))
            .collect();
        println!(
            "  {name} differs: {}",
            if line.is_empty() {
                "none".into()
            } else {
                line.join(", ")
            }
        );
    }
    println!(
        "  sized extents differ in {extent_faces}; glyphs differ in {glyph_faces} faces; largest advance difference {advance_max} px at {SIZE} px"
    );
    assert!(faces > 600, "{faces} faces compared");
    assert!(
        causes.iter().all(|per| per[0].0 == 0),
        "unexplained metric differences"
    );
    assert_eq!((extent_faces, glyph_faces), (0, 0));
    assert_eq!(advance_max, 0.0);
}

// why `field` of a face differs from CoreText's by `diff` em, as far as known; 0 when not
fn cause(fonts: &own::Fonts, id: FaceId, field: usize, diff: f32) -> usize {
    let Some(f) = fonts.face(id) else { return 0 };
    let o = f.info.os2.unwrap_or_default();
    let use_typo = o.fs_selection & 0x80 != 0;
    let cff = f.tables.cff.is_some();
    let lacks = |a: char, b: char| f.glyph(a as u32) == 0 && f.glyph(b as u32) == 0;
    match field {
        // CoreText scales CFF fonts by about 1 + 2e-6
        0..=2 if cff && diff <= 1e-5 => 1,
        // CoreText reads hhea even when the font asks for its typographic values
        0..=2 if use_typo => 4,
        3 if o.x_height == 0 && cff => 1,
        4 if o.cap_height == 0 && cff => 1,
        // CoreText makes up a height for these; how is not known
        3 if o.x_height == 0 && lacks('x', 'o') => 2,
        4 if o.cap_height == 0 && lacks('H', 'O') => 2,
        // CoreText makes up an underline; how is not known
        5 | 6 if f.info.underline_thickness == 0 => 3,
        // with the flag set CoreText truncates these to 1/65536 em
        5 | 6 if use_typo && diff <= 1e-4 => 4,
        _ => 0,
    }
}
