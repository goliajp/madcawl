//! Glyph coverage drawn here (`own`) next to CoreText's for the same glyphs of the same font files, TrueType
//! and CFF, at several sizes and pen offsets. The line is the text-pixel layer of the cross-implementation
//! comparison: each glyph's coverage sum within 8% or 64 of CoreText's (the larger), and its ink box within 1
//! pixel on every side.
//!
//! Below 16 pixels CoreText draws some heavy, round glyphs (Verdana's `%`, STIX Bold's `%` and `8` at 11 and
//! 13 pixels) up to about 13% lighter and with their round tops and bottoms pulled in by about half a pixel,
//! which an exact-area raster of the unhinted outline does not do; why is not known. There the sum line is not
//! held, only a ceiling of 15%, and the draws over 8% are counted.

#![allow(non_upper_case_globals)]

use crate::ct;
use crate::own::{self, Coverage};
use std::ffi::c_void;

type Ref = *const c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGAffineTransform {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
}

const kCGImageAlphaOnly: u32 = 7;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits: usize,
        row: usize,
        space: Ref,
        info: u32,
    ) -> Ref;
    fn CGContextRelease(ctx: Ref);
    fn CGContextSetTextMatrix(ctx: Ref, t: CGAffineTransform);
    fn CGContextSetShouldAntialias(ctx: Ref, on: bool);
    fn CGContextSetAllowsFontSmoothing(ctx: Ref, on: bool);
    fn CGContextSetShouldSmoothFonts(ctx: Ref, on: bool);
    fn CGContextSetAllowsFontSubpixelPositioning(ctx: Ref, on: bool);
    fn CGContextSetShouldSubpixelPositionFonts(ctx: Ref, on: bool);
    fn CGContextSetShouldSubpixelQuantizeFonts(ctx: Ref, on: bool);
    fn CGContextSetGrayFillColor(ctx: Ref, gray: f64, a: f64);
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTFontDrawGlyphs(
        font: Ref,
        glyphs: *const u16,
        positions: *const CGPoint,
        n: usize,
        ctx: Ref,
    );
}

// pixels of room around the own mask that CoreText's drawing gets
const MARGIN: i32 = 3;

/// CoreText's coverage of `glyph` of `font`, over the area of `own` widened by [`MARGIN`] on every side,
/// drawn as the CoreGraphics raster draws text (antialiased, no font smoothing, subpixel positions).
fn core_text(font: Ref, glyph: u16, offset: f64, own: &Coverage) -> Coverage {
    let (w, h) = (
        own.width as usize + 2 * MARGIN as usize,
        own.height as usize + 2 * MARGIN as usize,
    );
    let (left, top) = (own.left - MARGIN, own.top + MARGIN);
    let mut data = vec![0u8; w * h];
    // SAFETY: the context draws into `data`, `h` rows of `w` bytes, and is released here; `font` is a live
    // CTFont for the call
    unsafe {
        let ctx = CGBitmapContextCreate(
            data.as_mut_ptr().cast(),
            w,
            h,
            8,
            w,
            std::ptr::null(),
            kCGImageAlphaOnly,
        );
        assert!(!ctx.is_null());
        CGContextSetTextMatrix(
            ctx,
            CGAffineTransform {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
                tx: 0.0,
                ty: 0.0,
            },
        );
        CGContextSetShouldAntialias(ctx, true);
        CGContextSetAllowsFontSmoothing(ctx, false);
        CGContextSetShouldSmoothFonts(ctx, false);
        CGContextSetAllowsFontSubpixelPositioning(ctx, true);
        CGContextSetShouldSubpixelPositionFonts(ctx, true);
        CGContextSetShouldSubpixelQuantizeFonts(ctx, true);
        CGContextSetGrayFillColor(ctx, 1.0, 1.0);
        // the bitmap's bottom is y 0, y up
        let pen = CGPoint {
            x: -left as f64 + offset,
            y: h as f64 - top as f64,
        };
        CTFontDrawGlyphs(font, &glyph, &pen, 1, ctx);
        CGContextRelease(ctx);
    }
    Coverage {
        left,
        top,
        width: w as u32,
        height: h as u32,
        data,
    }
}

// the coverage of `c` at pixel (x right of the pen, y above the baseline to the pixel's top), 0 outside it
fn at(c: &Coverage, x: i32, y: i32) -> u8 {
    let (col, row) = (x - c.left, c.top - y);
    if col < 0 || row < 0 || col >= c.width as i32 || row >= c.height as i32 {
        return 0;
    }
    c.data[(row * c.width as i32 + col) as usize]
}

// the box of the pixels `c` covers at all, `[left, top, right, bottom]` in the coordinates of `at`
fn ink(c: &Coverage) -> Option<[i32; 4]> {
    let mut b: Option<[i32; 4]> = None;
    for row in 0..c.height as i32 {
        for col in 0..c.width as i32 {
            if c.data[(row * c.width as i32 + col) as usize] != 0 {
                let (x, y) = (c.left + col, c.top - row);
                b = Some(match b {
                    None => [x, y, x, y],
                    Some(v) => [v[0].min(x), v[1].max(y), v[2].max(x), v[3].min(y)],
                });
            }
        }
    }
    b
}

const FACES: [(&str, &str, &str); 8] = [
    ("Supplemental/Arial.ttf", "ArialMT", "agQ&@%8W"),
    ("Supplemental/Georgia.ttf", "Georgia", "agQ&@%8W"),
    (
        "Supplemental/Times New Roman.ttf",
        "TimesNewRomanPSMT",
        "agQ&@%8W",
    ),
    ("Supplemental/Verdana.ttf", "Verdana", "agQ&@%8W"),
    (
        "Supplemental/STIXGeneral.otf",
        "STIXGeneral-Regular",
        "agQ&@%8W",
    ),
    (
        "Supplemental/STIXGeneralBol.otf",
        "STIXGeneral-Bold",
        "agQ&@%8W",
    ),
    ("ヒラギノ角ゴシック W3.ttc", "HiraginoSans-W3", "ag漢字あ鬱"),
    ("ヒラギノ明朝 ProN.ttc", "HiraMinProN-W3", "ag漢字あ鬱"),
];
const SIZES: [f32; 5] = [11.0, 13.0, 16.0, 24.0, 48.0];
const OFFSETS: [f32; 2] = [0.0, 0.5];

#[test]
fn own_coverage_next_to_core_text() {
    let mut mine = own::Fonts::new();
    let mut theirs = ct::Fonts::new();
    // per glyph drawn: |own sum - ct sum| / ct sum
    let mut ratios = Vec::new();
    let (mut glyphs, mut over_line, mut small_over, mut box_off, mut px_max) = (0, 0, 0, 0, 0u8);
    let mut small_max = 0.0f64;
    let mut px_diff_sum = 0u64;
    let mut px_count = 0u64;
    for (file, ps, chars) in FACES {
        mine.add_file(&std::path::Path::new("/System/Library/Fonts").join(file))
            .expect(file);
        let id = mine.named(ps).unwrap_or_else(|| panic!("{ps} in {file}"));
        let cid = theirs.named(ps).expect(ps);
        assert_eq!(theirs.postscript_name(cid), ps);
        for ch in chars.chars() {
            let text: Vec<u16> = ch.to_string().encode_utf16().collect();
            let (mut g1, mut g2, mut a) = (Vec::new(), Vec::new(), Vec::new());
            mine.nominal_glyphs(id, 16.0, &text, &mut g1, &mut a);
            theirs.nominal_glyphs(cid, 16.0, &text, &mut g2, &mut a);
            assert_eq!(g1, g2, "{ps} {ch}");
            let g = g1[0];
            for size in SIZES {
                for offset in OFFSETS {
                    let mut c = Coverage::default();
                    assert!(mine.coverage(id, g, size, offset, &mut c), "{ps} {ch}");
                    let theirs_c = theirs
                        .with_ct_font(cid, size, |f| core_text(f, g, offset as f64, &c))
                        .expect("a size above 0");
                    glyphs += 1;
                    let (mut s1, mut s2) = (0u64, 0u64);
                    for y in (theirs_c.top - theirs_c.height as i32 + 1)..=theirs_c.top {
                        for x in theirs_c.left..theirs_c.left + theirs_c.width as i32 {
                            let (p, q) = (at(&c, x, y), at(&theirs_c, x, y));
                            s1 += p as u64;
                            s2 += q as u64;
                            if p != 0 || q != 0 {
                                let d = p.abs_diff(q);
                                px_max = px_max.max(d);
                                px_diff_sum += d as u64;
                                px_count += 1;
                            }
                        }
                    }
                    let diff = s1.abs_diff(s2);
                    let ratio = diff as f64 / s2.max(1) as f64;
                    ratios.push(ratio);
                    let line = (s2 as f64 * 0.08).max(64.0);
                    if size < 16.0 {
                        small_max = small_max.max(ratio);
                    }
                    if diff as f64 > line {
                        if size < 16.0 {
                            small_over += 1;
                        } else {
                            over_line += 1;
                        }
                        println!("{ps} {ch} {size}px +{offset}: own sum {s1} ct {s2}");
                        if std::env::var_os("MADCAWL_DUMP").is_some() {
                            for y in
                                ((theirs_c.top - theirs_c.height as i32 + 1)..=theirs_c.top).rev()
                            {
                                let row = |c: &Coverage| -> String {
                                    (theirs_c.left..theirs_c.left + theirs_c.width as i32)
                                        .map(|x| format!("{:02x}", at(c, x, y)))
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                };
                                println!("{}  |  {}", row(&c), row(&theirs_c));
                            }
                        }
                    }
                    let (b1, b2) = (ink(&c), ink(&theirs_c));
                    let near = match (b1, b2) {
                        (Some(p), Some(q)) => p.iter().zip(&q).all(|(a, b)| (a - b).abs() <= 1),
                        (None, None) => true,
                        _ => false,
                    };
                    if !near {
                        box_off += 1;
                        println!("{ps} {ch} {size}px +{offset}: ink own {b1:?} ct {b2:?}");
                    }
                }
            }
        }
    }
    ratios.sort_by(f64::total_cmp);
    let pick = |q: f64| ratios[((ratios.len() - 1) as f64 * q) as usize];
    println!(
        "coverage of {glyphs} glyph draws: sum difference p50 {:.4} p90 {:.4} p99 {:.4} max {:.4}; over the \
         line at 16 px and above {over_line}, below 16 px {small_over} (largest there {small_max:.4}); ink box off by more than 1 px {box_off}; per inked pixel mean |diff| {:.2}, max {px_max}",
        pick(0.5),
        pick(0.9),
        pick(0.99),
        pick(1.0),
        px_diff_sum as f64 / px_count.max(1) as f64,
    );
    assert!(glyphs >= 500, "{glyphs}");
    assert_eq!((over_line, box_off), (0, 0));
    assert!(small_max <= 0.15, "{small_max}");
}
