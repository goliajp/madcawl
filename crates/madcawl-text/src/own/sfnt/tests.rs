use super::build::*;
use super::cmap;
use super::glyf::OutlineSink;
use super::info::{FS_USE_TYPO_METRICS, Info};
use super::name;
use super::{face_count, table, tables};

pub(crate) const F: u16 = 1;
pub(crate) const I: u16 = 2;
pub(crate) const FI: u16 = 3;
pub(crate) const A: u16 = 4;
pub(crate) const V: u16 = 5;
pub(crate) const GRIN: u16 = 8;
pub(crate) const PAREN_OPEN: u16 = 9;
pub(crate) const PAREN_CLOSE: u16 = 10;
pub(crate) const ADVANCES: [u16; 11] = [500, 300, 250, 550, 600, 600, 450, 700, 1000, 333, 334];

/// How the sample font differs from one face to another.
pub(crate) struct Sample<'a> {
    pub family: &'a str,
    pub postscript: &'a str,
    pub weight: u16,
    pub selection: u16,
    /// Kerning from `GPOS` (A V -80 in format 1, V A -60 in format 2) when true, else from `kern` (A V -50).
    pub gpos: bool,
    /// A character mapped to glyph 7 besides the usual ones, when not 0.
    pub extra: u32,
    /// Tables written after the usual ones: one with the tag of a usual table replaces it, as the reader keeps
    /// the last of a tag.
    pub tables: &'a [(&'a [u8; 4], &'a [u8])],
}

pub(crate) const REGULAR: Sample = Sample {
    family: "Sample",
    postscript: "Sample-Regular",
    weight: 400,
    selection: 0x40,
    gpos: true,
    extra: 0,
    tables: &[],
};

/// A font of 11 glyphs: .notdef, f, i, the fi ligature, A, V, x, H, a grinning face drawn as a composite, and
/// two parentheses; upem 1000.
pub(crate) fn sample(s: &Sample, base: usize) -> Vec<u8> {
    let square: &[(i16, i16, bool)] = &[
        (0, 0, true),
        (400, 0, true),
        (400, 700, true),
        (0, 700, true),
    ];
    let diamond: &[(i16, i16, bool)] = &[
        (100, 0, false),
        (200, 100, false),
        (100, 200, false),
        (0, 100, false),
    ];
    let x: &[(i16, i16, bool)] = &[(0, 0, true), (300, 500, true), (0, 500, true)];
    let glyphs = vec![
        Vec::new(),
        simple_glyph(&[square]),
        simple_glyph(&[diamond]),
        simple_glyph(&[square, diamond]),
        simple_glyph(&[square]),
        simple_glyph(&[square]),
        simple_glyph(&[x]),
        simple_glyph(&[square]),
        composite_glyph(&[(F, 100, 50, 0), (I, 0, 0, 0x2000)]),
        simple_glyph(&[square]),
        simple_glyph(&[square]),
    ];
    let (glyf, loca) = glyf_loca(&glyphs);
    let mut map = vec![
        ('f' as u32, F),
        ('i' as u32, I),
        ('A' as u32, A),
        ('V' as u32, V),
        ('x' as u32, 6),
        ('H' as u32, 7),
        (0x1F600, GRIN),
        ('(' as u32, PAREN_OPEN),
        (')' as u32, PAREN_CLOSE),
    ];
    if s.extra != 0 {
        map.push((s.extra, 7));
    }
    let names = [(1, s.family), (2, "Regular"), (6, s.postscript)];
    let mut t: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (
            b"OS/2",
            os2(s.weight, 5, s.selection, [750, -250, 0], [0, 0]),
        ),
        (b"cmap", cmap(&map)),
        (b"glyf", glyf),
        (b"head", head(1000, true, 0)),
        (b"hhea", hhea(800, -200, 90, ADVANCES.len() as u16)),
        (b"hmtx", hmtx(&ADVANCES)),
        (b"loca", loca),
        (b"maxp", maxp(ADVANCES.len() as u16)),
        (b"name", name(&names)),
        (b"post", post(-100, 50)),
        (
            b"GSUB",
            layout(b"latn", b"liga", 4, 0, &[liga(&[(&[F, I], FI)])], Some(7)),
        ),
    ];
    if s.gpos {
        let mut first = vec![0; 11];
        first[V as usize] = 1;
        let mut second = vec![0; 11];
        second[A as usize] = 1;
        let pairs = [
            pair1(&[(A, V, -80)]),
            pair2(&first, &second, &[&[0, 0], &[0, -60]]),
        ];
        t.push((b"GPOS", layout(b"DFLT", b"kern", 2, 0, &pairs, None)));
    } else {
        t.push((b"kern", kern(&[(A, V, -50)])));
    }
    t.extend(s.tables.iter().map(|&(tag, data)| (tag, data.to_vec())));
    sfnt(&t, base)
}

#[derive(Default)]
pub(crate) struct Path(pub Vec<String>);

impl OutlineSink for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(format!("M{x} {y}"));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(format!("L{x} {y}"));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.push(format!("Q{cx} {cy} {x} {y}"));
    }
    fn cubic_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.0.push(format!("C{ax} {ay} {bx} {by} {x} {y}"));
    }
    fn close(&mut self) {
        self.0.push("Z".into());
    }
}

#[test]
fn reads_the_fixed_tables_and_names() {
    let data = sample(&REGULAR, 0);
    assert_eq!(face_count(&data), 1);
    let t = tables(&data, 0).expect("tables");
    let info = Info::read(&data, &t).expect("info");
    assert_eq!(info.units_per_em, 1000);
    assert!(info.long_loca);
    assert_eq!(info.num_glyphs, 11);
    assert_eq!(
        (info.hhea_ascender, info.hhea_descender, info.hhea_line_gap),
        (800, -200, 90)
    );
    assert_eq!(
        (info.underline_position, info.underline_thickness),
        (-100, 50)
    );
    let os2 = info.os2.expect("OS/2");
    assert_eq!((os2.typo_ascender, os2.typo_descender), (750, -250));
    assert_eq!(os2.fs_selection & FS_USE_TYPO_METRICS, 0);
    assert_eq!(
        (info.weight(), info.width(), info.italic()),
        (400, 5, false)
    );
    assert_eq!(info.advance(table(&data, t.hmtx), V), 600);
    // glyphs past the long metrics take the last one's advance
    let short = Info {
        num_h_metrics: 2,
        ..info
    };
    assert_eq!(short.advance(table(&data, t.hmtx), V), 300);
    let n = name::read(table(&data, t.name));
    assert_eq!(
        (n.family.as_str(), n.subfamily.as_str()),
        ("Sample", "Regular")
    );
    assert_eq!(n.postscript, "Sample-Regular");
    assert_eq!(n.typographic_family, "");
}

#[test]
fn maps_characters_through_formats_4_and_12() {
    let data = sample(&REGULAR, 0);
    let t = tables(&data, 0).expect("tables");
    let c = table(&data, t.cmap);
    let sub = cmap::choose(c).expect("a subtable");
    // the full-repertoire map wins
    assert_eq!(c.u16(sub.off as usize), Some(12));
    assert_eq!(cmap::glyph(c, sub, 'f' as u32), F);
    assert_eq!(cmap::glyph(c, sub, 0x1F600), GRIN);
    assert_eq!(cmap::glyph(c, sub, 'g' as u32), 0);
    assert_eq!(cmap::glyph(c, sub, 0x10FFFF), 0);
    let bmp = cmap::Subtable {
        off: 20,
        ..Default::default()
    };
    assert_eq!(c.u16(20), Some(4));
    for (cp, g) in [
        ('f', F),
        ('i', I),
        ('A', A),
        ('V', V),
        (')', PAREN_CLOSE),
        ('g', 0),
        ('\u{FFFF}', 0),
    ] {
        assert_eq!(cmap::glyph(c, bmp, cp as u32), g, "{cp:?}");
    }
    assert_eq!(cmap::glyph(c, bmp, 0x1F600), 0);
}

#[test]
fn draws_simple_composite_and_implied_point_outlines() {
    let data = sample(&REGULAR, 0);
    let t = tables(&data, 0).expect("tables");
    let info = Info::read(&data, &t).expect("info");
    let g = super::glyf::Glyf {
        glyf: table(&data, t.glyf),
        loca: table(&data, t.loca),
        long_loca: info.long_loca,
        num_glyphs: info.num_glyphs,
    };
    let mut p = Path::default();
    assert!(g.outline(F, &mut p));
    assert_eq!(p.0.join(" "), "M0 0 L400 0 L400 700 L0 700 L0 0 Z");
    // four off-curve points: the contour starts between the last and the first, and every on-curve point is
    // implied
    let mut p = Path::default();
    assert!(g.outline(I, &mut p));
    assert_eq!(
        p.0.join(" "),
        "M50 50 Q100 0 150 50 Q200 100 150 150 Q100 200 50 150 Q0 100 50 50 Z"
    );
    let mut p = Path::default();
    assert!(g.outline(GRIN, &mut p));
    assert_eq!(
        p.0.join(" "),
        "M100 50 L500 50 L500 750 L100 750 L100 50 Z \
         M25 25 Q50 0 75 25 Q100 50 75 75 Q50 100 25 75 Q0 50 25 25 Z"
    );
    assert_eq!(g.bbox(6), Some([0, 0, 300, 500]));
    assert_eq!(g.bbox(0), None);
    let mut p = Path::default();
    assert!(g.outline(0, &mut p) && p.0.is_empty());
    assert!(!g.outline(11, &mut p));
}

#[test]
fn reads_each_face_of_a_collection() {
    let bold = Sample {
        postscript: "Sample-Bold",
        weight: 700,
        ..REGULAR
    };
    let data = collection(&[&|b| sample(&REGULAR, b), &|b| sample(&bold, b)]);
    assert_eq!(face_count(&data), 2);
    let names: Vec<_> = (0..2)
        .map(|k| {
            let t = tables(&data, k).expect("tables");
            let info = Info::read(&data, &t).expect("info");
            (name::read(table(&data, t.name)).postscript, info.weight())
        })
        .collect();
    assert_eq!(
        names,
        [("Sample-Regular".into(), 400), ("Sample-Bold".into(), 700)]
    );
    assert!(tables(&data, 2).is_none());
}

#[test]
fn a_self_referencing_composite_stops() {
    let (glyf, loca) = glyf_loca(&[Vec::new(), composite_glyph(&[(1, 0, 0, 0), (1, 5, 5, 0)])]);
    let g = super::glyf::Glyf {
        glyf: super::Bytes(&glyf),
        loca: super::Bytes(&loca),
        long_loca: true,
        num_glyphs: 2,
    };
    assert!(!g.outline(1, &mut Path::default()));
}

#[derive(Default)]
pub(crate) struct Count(pub u64);

impl OutlineSink for Count {
    fn move_to(&mut self, _: f32, _: f32) {
        self.0 += 1;
    }
    fn line_to(&mut self, _: f32, _: f32) {
        self.0 += 1;
    }
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {
        self.0 += 1;
    }
    fn cubic_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
        self.0 += 1;
    }
    fn close(&mut self) {
        self.0 += 1;
    }
}

#[test]
fn a_composite_of_a_many_point_glyph_draws_at_most_65536_points() {
    // one contour of 65536 on-curve points at the origin: 256 flags each repeated 255 times, with no deltas,
    // in about 520 bytes
    let mut dense = Vec::new();
    u16s(&mut dense, &[1, 0, 0, 0, 0, 65535, 0]);
    for _ in 0..256 {
        dense.extend([1 | 8 | 16 | 32, 255]);
    }
    let parts = vec![(1, 0, 0, 0); 1000];
    let (glyf, loca) = glyf_loca(&[Vec::new(), dense, composite_glyph(&parts)]);
    let g = super::glyf::Glyf {
        glyf: super::Bytes(&glyf),
        loca: super::Bytes(&loca),
        long_loca: true,
        num_glyphs: 3,
    };
    let mut c = Count::default();
    assert!(g.outline(1, &mut c));
    // a move, a line to each point after the first, the line back to the start and the close
    assert_eq!(c.0, 65538);
    // the composite draws its first component, and its second would pass the limit
    let mut c = Count::default();
    assert!(!g.outline(2, &mut c));
    assert_eq!(c.0, 65538);
}

#[test]
fn a_macintosh_roman_map_gives_only_ascii() {
    let mut t = Vec::new();
    u16s(&mut t, &[0, 1, 1, 0, 0, 12, 0, 262, 0]);
    let mut ids = [0u8; 256];
    ids[0x41] = 5;
    // Mac Roman 0xE9 is È, not é
    ids[0xE9] = 6;
    t.extend(ids);
    let c = super::Bytes(&t);
    let sub = cmap::choose(c).expect("a subtable");
    assert!(sub.mac_roman);
    assert_eq!(cmap::glyph(c, sub, 'A' as u32), 5);
    assert_eq!(cmap::glyph(c, sub, 0xE9), 0);
}
