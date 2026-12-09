//! The WebP encoder, and the own raster's PNG encoder, checked against a decoder they share nothing with:
//! ImageIO's.

#![cfg(target_os = "macos")]

use std::ffi::c_void;

use madcawl_paint::{Bitmap, encode_webp};

type Ref = *const c_void;

#[repr(C)]
struct CGRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataCreate(alloc: Ref, bytes: *const u8, len: isize) -> Ref;
    fn CFRelease(cf: Ref);
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: Ref;
    fn CGColorSpaceCreateWithName(name: Ref) -> Ref;
    fn CGBitmapContextCreate(
        data: *mut c_void,
        w: usize,
        h: usize,
        bits: usize,
        stride: usize,
        cs: Ref,
        info: u32,
    ) -> Ref;
    fn CGContextDrawImage(ctx: Ref, r: CGRect, img: Ref);
    fn CGImageGetWidth(img: Ref) -> usize;
    fn CGImageGetHeight(img: Ref) -> usize;
}

#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    fn CGImageSourceCreateWithData(data: Ref, opts: Ref) -> Ref;
    fn CGImageSourceCreateImageAtIndex(src: Ref, i: usize, opts: Ref) -> Ref;
}

const PREMULTIPLIED_BGRA: u32 = 2 | 2 << 12;

/// The file decoded by ImageIO and drawn into a premultiplied BGRA bitmap.
fn imageio_decode(file: &[u8]) -> Bitmap {
    // SAFETY: each object is checked and released; the context draws into `data`, which outlives it
    unsafe {
        let d = CFDataCreate(std::ptr::null(), file.as_ptr(), file.len() as isize);
        let src = CGImageSourceCreateWithData(d, std::ptr::null());
        assert!(!src.is_null(), "ImageIO takes the data");
        let img = CGImageSourceCreateImageAtIndex(src, 0, std::ptr::null());
        assert!(!img.is_null(), "ImageIO decodes the file");
        let (w, h) = (CGImageGetWidth(img), CGImageGetHeight(img));
        let mut data = vec![0u8; w * h * 4];
        let cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        let ctx = CGBitmapContextCreate(
            data.as_mut_ptr().cast(),
            w,
            h,
            8,
            w * 4,
            cs,
            PREMULTIPLIED_BGRA,
        );
        assert!(!ctx.is_null());
        let r = CGRect {
            x: 0.0,
            y: 0.0,
            w: w as f64,
            h: h as f64,
        };
        CGContextDrawImage(ctx, r, img);
        for o in [ctx, cs, img, src, d] {
            CFRelease(o);
        }
        Bitmap {
            width: w,
            height: h,
            data,
        }
    }
}

fn bitmap(width: usize, height: usize, f: impl Fn(usize, usize) -> [u8; 4]) -> Bitmap {
    let data = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| f(x, y))
        .collect();
    Bitmap {
        width,
        height,
        data,
    }
}

fn noise(x: usize, y: usize) -> u32 {
    let mut s = (x as u32).wrapping_mul(2_654_435_761) ^ (y as u32).wrapping_mul(40_503);
    s ^= s >> 13;
    s.wrapping_mul(0x5bd1_e995)
}

#[test]
fn imageio_reads_opaque_pages_exactly() {
    let page = bitmap(301, 157, |x, y| {
        let s = noise(x, y);
        match (x / 16 + y / 9) % 4 {
            0 => [255, 255, 255, 255],
            1 => [s as u8, (s >> 8) as u8, (s >> 16) as u8, 255],
            2 => [40, 90, (y * 7) as u8, 255],
            _ => [(x * 3) as u8, (x * 5) as u8, 200, 255],
        }
    });
    let flat = bitmap(800, 600, |_, y| match y {
        100..104 => [30, 30, 30, 255],
        _ => [255, 255, 255, 255],
    });
    for bm in [page, flat, bitmap(1, 1, |_, _| [1, 2, 3, 255])] {
        let back = imageio_decode(&encode_webp(&bm));
        assert_eq!((back.width, back.height), (bm.width, bm.height));
        assert!(back.data == bm.data, "{}x{} differs", bm.width, bm.height);
    }
}

#[test]
fn imageio_reads_translucent_pixels() {
    let bm = bitmap(64, 8, |x, y| {
        let a = (x * 4 + y) as u8;
        let s = noise(x, y);
        // premultiplied: no channel above alpha
        [
            s as u8 % (a / 2 + 1),
            (s >> 8) as u8 % (a / 3 + 1),
            a / 2,
            a,
        ]
    });
    let back = imageio_decode(&encode_webp(&bm));
    for (i, (a, b)) in bm.data.iter().zip(&back.data).enumerate() {
        assert!(a.abs_diff(*b) <= 2, "byte {i}: {a} wrote, {b} read");
    }
}

#[cfg(feature = "own")]
#[test]
fn imageio_reads_the_own_png_exactly_and_translucent_pixels_closely() {
    use madcawl_paint::raster::encode_png;
    let opaque = bitmap(301, 157, |x, y| {
        let s = noise(x, y);
        match (x / 16 + y / 9) % 3 {
            0 => [255, 255, 255, 255],
            1 => [s as u8, (s >> 8) as u8, (s >> 16) as u8, 255],
            _ => [(x * 3) as u8, (x * 5) as u8, 200, 255],
        }
    });
    let png = encode_png(&opaque).unwrap();
    assert_eq!(png[25], 2, "truecolor without alpha");
    let back = imageio_decode(&png);
    assert_eq!((back.width, back.height), (301, 157));
    assert!(back.data == opaque.data, "opaque pixels read back exactly");
    let translucent = bitmap(64, 8, |x, y| {
        let a = (x * 4 + y) as u8;
        let s = noise(x, y);
        [
            s as u8 % (a / 2 + 1),
            (s >> 8) as u8 % (a / 3 + 1),
            a / 2,
            a,
        ]
    });
    let png = encode_png(&translucent).unwrap();
    assert_eq!(png[25], 6, "truecolor with alpha");
    let back = imageio_decode(&png);
    for (i, (a, b)) in translucent.data.iter().zip(&back.data).enumerate() {
        assert!(a.abs_diff(*b) <= 1, "byte {i}: {a} wrote, {b} read");
    }
    assert_eq!(
        encode_png(&translucent).unwrap(),
        png,
        "the same bytes again"
    );
}
