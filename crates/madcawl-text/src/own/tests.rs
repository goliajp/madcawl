use super::sfnt::tests::{F, GRIN, I, REGULAR, Sample, sample};
use super::{Fonts, Scratch, shape};
use crate::face::FaceId;
use crate::shape::{Glyph, RunSpec};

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
