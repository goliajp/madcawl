use super::sfnt::tests::{
    A, ADVANCES, F, FI, GRIN, I, PAREN_CLOSE, PAREN_OPEN, REGULAR, Sample, V, sample,
};
use super::{Fonts, Scratch, shape};
use crate::face::FaceId;
use crate::shape::{Glyph, NO_LIGATURES, RunSpec};

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn family() -> Fonts {
    let mut fonts = Fonts::new();
    for s in [
        Sample {
            postscript: "Sample-Light",
            weight: 300,
            ..REGULAR
        },
        REGULAR,
        Sample {
            postscript: "Sample-Bold",
            weight: 700,
            selection: 0x20,
            ..REGULAR
        },
        Sample {
            postscript: "Sample-Italic",
            selection: 1,
            ..REGULAR
        },
    ] {
        assert_eq!(fonts.add_data(sample(&s, 0)), 1);
    }
    fonts
}

fn run(fonts: &mut Fonts, face: FaceId, text: &str, rtl: bool, features: u32) -> (Vec<Glyph>, f32) {
    let spec = RunSpec {
        face,
        size: 20.0,
        rtl,
        features,
        base: 3,
    };
    let mut out = Vec::new();
    let advance = shape(fonts, &spec, &u16s(text), &mut Scratch::default(), &mut out);
    (out, advance)
}

#[test]
fn without_fonts_every_request_gets_face_0_and_no_glyphs() {
    let mut fonts = Fonts::new();
    assert_eq!(fonts.select(&["serif"], 400.0, false), FaceId(0));
    assert_eq!(fonts.metrics(FaceId(0)), Default::default());
    assert!(fonts.covers(FaceId(0), &u16s("a"), &mut Vec::new()));
    assert_eq!(
        run(&mut fonts, FaceId(0), "abc", false, 0),
        (Vec::new(), 0.0)
    );
    assert_eq!(fonts.add_data(b"not a font".to_vec()), 0);
}

#[test]
fn matches_weight_and_style_as_css_fonts_4_says() {
    let mut fonts = family();
    let ps = |fonts: &mut Fonts, w: f32, italic: bool| {
        let f = fonts.select(&["No Such", "sample"], w, italic);
        fonts.postscript_name(f).to_owned()
    };
    assert_eq!(ps(&mut fonts, 400.0, false), "Sample-Regular");
    // between 400 and 500: up to 500 first, then down
    assert_eq!(ps(&mut fonts, 450.0, false), "Sample-Regular");
    // below 400: down first, then up
    assert_eq!(ps(&mut fonts, 350.0, false), "Sample-Light");
    assert_eq!(ps(&mut fonts, 100.0, false), "Sample-Light");
    // above 500: up first, then down
    assert_eq!(ps(&mut fonts, 600.0, false), "Sample-Bold");
    assert_eq!(ps(&mut fonts, 900.0, false), "Sample-Bold");
    // style before weight
    assert_eq!(ps(&mut fonts, 700.0, true), "Sample-Italic");
    assert_eq!(fonts.family_name(FaceId(0)), "Sample");
    assert_eq!(fonts.named("Sample-Bold"), Some(FaceId(2)));
    assert_eq!(fonts.named("Nope"), None);
}

#[test]
fn maps_generic_families_through_the_callers_table() {
    let mut fonts = family();
    let other = Sample {
        family: "Other",
        postscript: "Other-Regular",
        ..REGULAR
    };
    fonts.add_data(sample(&other, 0));
    let other = FaceId(4);
    // an unmapped generic family matches nothing, and the system font is the first face
    assert_eq!(fonts.select(&["serif"], 400.0, false), FaceId(0));
    fonts.set_generic("serif", "Other");
    fonts.set_generic("sans-serif", "Sample");
    assert_eq!(fonts.select(&["serif"], 400.0, false), other);
    assert_eq!(fonts.select(&["SERIF"], 400.0, false), other);
    assert_eq!(fonts.select(&["system-ui"], 700.0, false), FaceId(2));
    assert_eq!(fonts.system(), FaceId(1));
    assert_eq!(fonts.select(&["monospace", "Other"], 400.0, false), other);
}

#[test]
fn falls_back_in_the_callers_order() {
    let mut fonts = family();
    for (fam, ps) in [("Second", "Second-Regular"), ("Third", "Third-Regular")] {
        let s = Sample {
            family: fam,
            postscript: ps,
            extra: 'g' as u32,
            ..REGULAR
        };
        fonts.add_data(sample(&s, 0));
    }
    let (base, second, third) = (FaceId(1), FaceId(4), FaceId(5));
    let latin = madcawl_unicode::Script::Latin;
    let mut g = Vec::new();
    assert!(!fonts.covers(base, &u16s("g"), &mut g));
    assert!(fonts.covers(base, &u16s("fi\u{1F600}"), &mut g));
    assert_eq!(g, [F, I, GRIN, 0]);
    // no order given: the faces in the order added
    assert_eq!(fonts.fallback(base, latin, &u16s("g"), &mut g), second);
    assert_eq!(fonts.fallback_stats(), (1, 0));
    fonts.set_fallback(&["Third", "Second"]);
    assert_eq!(fonts.fallback(base, latin, &u16s("g"), &mut g), third);
    // nothing has U+0100: the base face stands
    assert_eq!(fonts.fallback(base, latin, &u16s("\u{100}"), &mut g), base);
}

#[test]
fn shapes_with_ligatures_kerning_and_clusters() {
    let mut fonts = family();
    let face = FaceId(1);
    let (glyphs, advance) = run(&mut fonts, face, "fiAV", false, 0);
    let ids: Vec<u16> = glyphs.iter().map(|g| g.id).collect();
    assert_eq!(ids, [FI, A, V]);
    let clusters: Vec<u32> = glyphs.iter().map(|g| g.cluster).collect();
    assert_eq!(clusters, [3, 5, 6]);
    // 20 px at 1000 units per em: A kerned by -80 before V
    let px = |u: i32| (u as f64 * (20.0 / 1000.0)) as f32;
    assert_eq!(glyphs[0].advance, px(ADVANCES[FI as usize] as i32));
    assert_eq!(glyphs[1].advance, px(600 - 80));
    // the total is summed in f64 before it is narrowed
    let px64 = |u: i32| u as f64 * (20.0 / 1000.0);
    assert_eq!(advance, (px64(550) + px64(520) + px64(600)) as f32);
    // the class pair V A from the second subtable
    let (glyphs, _) = run(&mut fonts, face, "VA", false, 0);
    assert_eq!(glyphs[0].advance, px(600 - 60));
    let (glyphs, _) = run(&mut fonts, face, "fi", false, NO_LIGATURES);
    assert_eq!(glyphs.iter().map(|g| g.id).collect::<Vec<_>>(), [F, I]);
}

#[test]
fn kerns_from_the_legacy_table_without_gpos() {
    let mut fonts = Fonts::new();
    fonts.add_data(sample(
        &Sample {
            gpos: false,
            ..REGULAR
        },
        0,
    ));
    let (glyphs, _) = run(&mut fonts, FaceId(0), "AV", false, 0);
    assert_eq!(
        glyphs[0].advance,
        ((600 - 50) as f64 * (20.0 / 1000.0)) as f32
    );
}

#[test]
fn right_to_left_runs_are_reversed_and_mirrored() {
    let mut fonts = family();
    let (glyphs, _) = run(&mut fonts, FaceId(1), "(A\u{1F600}", true, 0);
    let ids: Vec<u16> = glyphs.iter().map(|g| g.id).collect();
    assert_eq!(ids, [GRIN, A, PAREN_CLOSE]);
    let clusters: Vec<u32> = glyphs.iter().map(|g| g.cluster).collect();
    assert_eq!(clusters, [5, 4, 3]);
    let (glyphs, _) = run(&mut fonts, FaceId(1), "(", false, 0);
    assert_eq!(glyphs[0].id, PAREN_OPEN);
}

#[test]
fn counts_characters_of_scripts_needing_complex_shaping() {
    let mut fonts = family();
    run(&mut fonts, FaceId(1), "Aب\u{0915}", false, 0);
    assert_eq!(fonts.complex_chars(), 2);
}

#[test]
fn metrics_are_hhea_unless_the_font_asks_for_typographic_ones() {
    let mut fonts = Fonts::new();
    fonts.add_data(sample(&REGULAR, 0));
    fonts.add_data(sample(
        &Sample {
            selection: 0x80,
            ..REGULAR
        },
        0,
    ));
    let m = fonts.metrics(FaceId(0));
    // ascent, descent and leading in 1/65536 em, rounded to nearest
    let fixed = |n: i32| n as f32 / 65536.0;
    assert_eq!(
        (m.ascent, m.descent, m.leading),
        (fixed(52429), fixed(13107), fixed(5898))
    );
    // x and cap height come from the outlines of x and H when OS/2 leaves them 0
    assert_eq!((m.x_height, m.cap_height), (0.5, 0.7));
    assert_eq!((m.underline_position, m.underline_thickness), (-0.1, 0.05));
    assert_eq!(m.units_per_em, 1000);
    let t = fonts.metrics(FaceId(1));
    assert_eq!((t.ascent, t.descent, t.leading), (0.75, 0.25, 0.0));
    assert_eq!(
        fonts.sized_extent(FaceId(0), 20.0),
        (
            52429.0 / 65536.0 * 1000.0 * (20.0 / 1000.0),
            13107.0 / 65536.0 * 1000.0 * (20.0 / 1000.0)
        )
    );
    let (mut g, mut a) = (Vec::new(), Vec::new());
    let total = fonts.nominal_glyphs(FaceId(0), 10.0, &u16s("f\u{1F600}"), &mut g, &mut a);
    assert_eq!(
        (g, a, total),
        (vec![F, GRIN, 0], vec![3.0, 10.0, 0.0], 13.0)
    );
}

// every truncation, and every byte replaced by 0x00 and 0xFF, of the sample font: reading, shaping and drawing
// it must not panic
#[test]
fn malformed_fonts_do_not_panic() {
    let good = sample(&REGULAR, 0);
    let text = u16s("fiAVx(\u{1F600}g");
    let mut variants: Vec<Vec<u8>> = (0..good.len()).map(|n| good[..n].to_vec()).collect();
    for k in 0..good.len() {
        for b in [0x00, 0xFF] {
            let mut v = good.clone();
            v[k] = b;
            variants.push(v);
        }
    }
    let mut read = 0;
    for v in variants {
        let mut fonts = Fonts::new();
        if fonts.add_data(v) == 0 {
            continue;
        }
        read += 1;
        let face = fonts.select(&["Sample"], 400.0, false);
        run(&mut fonts, face, "fiAVx(\u{1F600}g", false, 0);
        run(&mut fonts, face, "fiAVx(\u{1F600}g", true, 0);
        fonts.covers(face, &text, &mut Vec::new());
        for g in 0..12 {
            fonts.outline(face, g, &mut super::sfnt::tests::Path::default());
        }
    }
    // the sweep is a measure only if most variants still read as fonts
    assert!(read > good.len(), "{read} of {} read", 3 * good.len());
}

#[test]
fn counts_bold_and_italic_requests_answered_by_the_nearest_face() {
    let mut fonts = family();
    // the family has no bold italic: the italic is taken as it is
    let f = fonts.select(&["Sample"], 700.0, true);
    assert_eq!(fonts.postscript_name(f), "Sample-Italic");
    assert_eq!(fonts.nearest_styles(), 1);
    fonts.select(&["Sample"], 700.0, false);
    fonts.select(&["Sample"], 400.0, true);
    fonts.select(&["Sample"], 500.0, false);
    assert_eq!(fonts.nearest_styles(), 1);
    // a request answered from the cache counts again
    fonts.select(&["Sample"], 700.0, true);
    assert_eq!(fonts.nearest_styles(), 2);
    // a family with no bold
    let mut fonts = Fonts::new();
    fonts.add_data(sample(&REGULAR, 0));
    fonts.select(&["Sample"], 600.0, false);
    assert_eq!(fonts.nearest_styles(), 1);
}

#[test]
fn a_character_no_face_has_is_searched_for_once() {
    let mut fonts = family();
    let latin = madcawl_unicode::Script::Latin;
    let mut g = Vec::new();
    for _ in 0..3 {
        assert_eq!(
            fonts.fallback(FaceId(1), latin, &u16s("\u{100}"), &mut g),
            FaceId(1)
        );
    }
    assert_eq!(fonts.uncovered_stats(), (1, 2));
    // a face added later may have it
    fonts.add_data(sample(
        &Sample {
            family: "Wide",
            postscript: "Wide-Regular",
            extra: 0x100,
            ..REGULAR
        },
        0,
    ));
    assert_eq!(
        fonts.fallback(FaceId(1), latin, &u16s("\u{100}"), &mut g),
        FaceId(4)
    );
    assert_eq!(fonts.uncovered_stats(), (0, 2));
}
