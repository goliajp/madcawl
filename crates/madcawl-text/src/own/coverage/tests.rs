use super::{Coverage, fill_lines};
use crate::face::FaceId;
use crate::own::Fonts;
use crate::own::sfnt::tests::{F, FI, I, REGULAR, sample};

// a closed polygon of points, as lines
fn polygon(pts: &[(f32, f32)]) -> Vec<[f32; 4]> {
    (0..pts.len())
        .map(|k| {
            let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
            [a.0, a.1, b.0, b.1]
        })
        .collect()
}

fn mask(lines: &[[f32; 4]]) -> Coverage {
    let mut c = Coverage::default();
    assert!(fill_lines(lines, &mut c));
    c
}

fn byte(v: f32) -> u8 {
    (v * 255.0 + 0.5) as u8
}

/// FNV-1a over a mask's place, size and bytes.
pub(crate) fn hash(c: &Coverage) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let head = [c.left, c.top, c.width as i32, c.height as i32];
    for b in head
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .chain(c.data.iter().copied())
    {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[test]
fn a_rectangle_covers_each_pixel_by_its_area() {
    // x 0.5 to 3.5, y 0.25 to 2.75 (y down)
    let c = mask(&polygon(&[
        (0.5, 0.25),
        (0.5, 2.75),
        (3.5, 2.75),
        (3.5, 0.25),
    ]));
    assert_eq!((c.left, c.top, c.width, c.height), (0, 0, 4, 3));
    let cols = [0.5, 1.0, 1.0, 0.5];
    let rows = [0.75, 1.0, 0.75];
    for (r, ry) in rows.iter().enumerate() {
        for (k, cx) in cols.iter().enumerate() {
            assert_eq!(c.data[r * 4 + k], byte(ry * cx), "row {r} col {k}");
        }
    }
}

#[test]
fn a_slanted_edge_covers_the_area_under_it() {
    // a triangle of area 8 over 4 x 4 pixels: the coverage sums to 8 pixels' worth
    let c = mask(&polygon(&[(0.0, 0.0), (4.0, 4.0), (0.0, 4.0)]));
    let total: u32 = c.data.iter().map(|&v| v as u32).sum();
    assert!((total as i32 - 8 * 255).abs() <= 8, "{total}");
    // pixels the diagonal halves
    for k in 0..4 {
        assert_eq!(c.data[k * 4 + k], 128, "{k}");
    }
}

#[test]
fn overlapping_contours_follow_their_winding() {
    let outer = [(0.0, 0.0), (0.0, 4.0), (4.0, 4.0), (4.0, 0.0)];
    let inner = [(1.0, 1.0), (1.0, 3.0), (3.0, 3.0), (3.0, 1.0)];
    let reversed = [(1.0, 1.0), (3.0, 1.0), (3.0, 3.0), (1.0, 3.0)];
    // turning the same way: covered once
    let same = mask(&[polygon(&outer), polygon(&inner)].concat());
    assert!(same.data.iter().all(|&v| v == 255));
    // turning the other way: a hole
    let hole = mask(&[polygon(&outer), polygon(&reversed)].concat());
    assert_eq!(hole.data[4 + 1], 0);
    assert_eq!(hole.data[0], 255);
}

#[test]
fn a_malformed_or_huge_outline_draws_nothing() {
    let mut c = Coverage::default();
    assert!(!fill_lines(&[[0.0, 0.0, f32::NAN, 1.0]], &mut c));
    assert!(!fill_lines(
        &polygon(&[(0.0, 0.0), (0.0, 3000.0), (1.0, 0.0)]),
        &mut c
    ));
    assert!(fill_lines(&[], &mut c) && c == Coverage::default());
}

#[test]
fn glyphs_of_a_font_draw_the_same_masks_every_time() {
    let mut fonts = Fonts::new();
    fonts.add_data(sample(&REGULAR, 0));
    let mut c = Coverage::default();
    // the square of glyph f, 400 x 700 units at 20 px: 8 x 14 pixels, all covered
    assert!(fonts.coverage(FaceId(0), F, 20.0, 0.0, &mut c));
    assert_eq!((c.left, c.top, c.width, c.height), (0, 14, 8, 14));
    assert!(c.data.iter().all(|&v| v == 255));
    // a quarter pixel right: the first and last columns a quarter and three quarters covered
    assert!(fonts.coverage(FaceId(0), F, 20.0, 0.25, &mut c));
    assert_eq!((c.left, c.width), (0, 9));
    assert_eq!((c.data[0], c.data[8]), (191, 64));
    assert!(fonts.coverage(FaceId(0), 0, 20.0, 0.0, &mut c) && c.width == 0);
    assert!(!fonts.coverage(FaceId(0), 99, 20.0, 0.0, &mut c));
    assert!(!fonts.coverage(FaceId(0), F, f32::NAN, 0.0, &mut c));
    let mut hashes = Vec::new();
    for (g, size, offset) in [(I, 13.0, 0.0), (I, 16.0, 0.5), (FI, 37.5, 0.75)] {
        assert!(fonts.coverage(FaceId(0), g, size, offset, &mut c));
        hashes.push(format!("{:016x}", hash(&c)));
    }
    println!("sample masks: {hashes:?}");
    assert_eq!(hashes, SAMPLE_HASHES);
}

const SAMPLE_HASHES: [&str; 3] = ["b296e4bb4b19ef2d", "d13e42d6411fd1c3", "d025d5c5da2deff5"];

/// Masks of system font glyphs, TrueType and CFF, whose hashes are fixed: drawn on any machine from the same
/// font files they must come out the same. A file of another length (another system version) is passed
/// over.
#[cfg(target_os = "macos")]
#[test]
fn system_glyph_masks_have_fixed_hashes() {
    let cases: [(&str, u64, char, f32, f32, &str); 4] = [
        (
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            773_236,
            'g',
            16.0,
            0.0,
            "4e6034c952a4b102",
        ),
        (
            "/System/Library/Fonts/Supplemental/Georgia.ttf",
            379_588,
            '&',
            31.0,
            0.25,
            "4292b13a33c249f5",
        ),
        (
            "/System/Library/Fonts/Supplemental/STIXGeneral.otf",
            369_156,
            'g',
            16.0,
            0.0,
            "ae28f041e29561ce",
        ),
        (
            "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
            7_848_412,
            '漢',
            24.0,
            0.5,
            "d0630bc268692c15",
        ),
    ];
    let mut got = Vec::new();
    for (path, _, ch, size, offset, _) in cases {
        let data = std::fs::read(path).expect(path);
        let mut fonts = Fonts::new();
        let len = data.len() as u64;
        fonts.add_data(data);
        let f = fonts.face(FaceId(0)).expect("face");
        let g = f.glyph(ch as u32);
        let mut c = Coverage::default();
        assert!(fonts.coverage(FaceId(0), g, size, offset, &mut c), "{path}");
        got.push((len, format!("{:016x}", hash(&c))));
    }
    println!("system masks: {got:?}");
    for ((path, len, .., want), (have_len, h)) in cases.iter().zip(&got) {
        if *len == *have_len {
            assert_eq!(h, want, "{path}");
        } else {
            println!("{path}: {have_len} bytes, the hash is for {len}: passed over");
        }
    }
}
