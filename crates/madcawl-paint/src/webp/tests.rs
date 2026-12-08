//! The encoder against a small VP8L decoder of the part of the format it writes; the decoder knows
//! nothing of the encoder's tables, it reads the codes the stream itself carries.

use super::*;

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn bit(&mut self) -> u32 {
        let b = (self.data[self.pos / 8] >> (self.pos % 8)) & 1;
        self.pos += 1;
        b as u32
    }

    fn bits(&mut self, n: u32) -> u32 {
        (0..n).fold(0, |v, i| v | self.bit() << i)
    }
}

// a prefix code as (length, code) to symbol, read one bit at a time, first bit the code's highest
struct Decoder {
    table: Vec<(u8, u16, usize)>,
}

impl Decoder {
    fn from_lens(lens: &[u8]) -> Decoder {
        let mut syms: Vec<(u8, usize)> = (0..lens.len())
            .filter(|&s| lens[s] > 0)
            .map(|s| (lens[s], s))
            .collect();
        syms.sort();
        if let [(_, s)] = syms[..] {
            return Decoder {
                table: vec![(0, 0, s)],
            };
        }
        let mut table = Vec::new();
        let (mut code, mut len) = (0u16, 0u8);
        for (l, s) in syms {
            code <<= l - len;
            len = l;
            table.push((l, code, s));
            code += 1;
        }
        Decoder { table }
    }

    fn read(&self, r: &mut Reader) -> usize {
        let (mut code, mut len) = (0u16, 0u8);
        loop {
            if let Some(&(_, _, s)) = self.table.iter().find(|e| e.0 == len && e.1 == code) {
                return s;
            }
            code = code << 1 | r.bit() as u16;
            len += 1;
            assert!(len <= 15, "no symbol has this code");
        }
    }
}

fn read_code(r: &mut Reader, size: usize) -> Decoder {
    if r.bit() == 1 {
        let n = r.bit() + 1;
        let first8 = r.bit();
        let mut lens = vec![0u8; size];
        lens[r.bits(1 + 7 * first8) as usize] = 1;
        if n == 2 {
            lens[r.bits(8) as usize] = 1;
        }
        return Decoder::from_lens(&lens);
    }
    let order = [
        17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    ];
    let n = r.bits(4) + 4;
    let mut cl = [0u8; 19];
    for &s in &order[..n as usize] {
        cl[s] = r.bits(3) as u8;
    }
    let cl = Decoder::from_lens(&cl);
    assert_eq!(r.bit(), 0, "the encoder writes every length");
    let mut lens = Vec::new();
    let mut prev = 8u8;
    while lens.len() < size {
        match cl.read(r) {
            l @ 0..=15 => {
                lens.push(l as u8);
                if l > 0 {
                    prev = l as u8;
                }
            }
            16 => lens.extend(std::iter::repeat_n(prev, 3 + r.bits(2) as usize)),
            17 => lens.extend(std::iter::repeat_n(0, 3 + r.bits(3) as usize)),
            _ => lens.extend(std::iter::repeat_n(0, 11 + r.bits(7) as usize)),
        }
    }
    assert_eq!(lens.len(), size);
    Decoder::from_lens(&lens)
}

fn read_prefixed(r: &mut Reader, sym: usize) -> u32 {
    let sym = sym as u32;
    if sym < 4 {
        return sym + 1;
    }
    let extra = (sym - 2) >> 1;
    let offset = (2 + (sym & 1)) << extra;
    offset + r.bits(extra) + 1
}

/// The ARGB pixels of a WebP this encoder wrote, and its size.
fn decode(file: &[u8]) -> (usize, usize, Vec<u32>) {
    assert_eq!(&file[..4], b"RIFF");
    assert_eq!(
        u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize,
        file.len() - 8
    );
    assert_eq!(&file[8..16], b"WEBPVP8L");
    let len = u32::from_le_bytes(file[16..20].try_into().unwrap()) as usize;
    let mut r = Reader {
        data: &file[20..20 + len],
        pos: 0,
    };
    assert_eq!(r.bits(8), 0x2f);
    let w = r.bits(14) as usize + 1;
    let h = r.bits(14) as usize + 1;
    r.bits(1);
    assert_eq!(r.bits(3), 0);
    let mut green_sub = false;
    while r.bit() == 1 {
        assert_eq!(r.bits(2), 2, "only subtract green is written");
        green_sub = true;
    }
    assert_eq!(r.bit(), 0, "no colour cache");
    assert_eq!(r.bit(), 0, "no meta codes");
    let codes = [GREEN, 256, 256, 256, DIST].map(|n| read_code(&mut r, n));
    let mut px: Vec<u32> = Vec::with_capacity(w * h);
    while px.len() < w * h {
        let g = codes[0].read(&mut r);
        if g < 256 {
            let red = codes[1].read(&mut r) as u32;
            let blue = codes[2].read(&mut r) as u32;
            let a = codes[3].read(&mut r) as u32;
            px.push(a << 24 | red << 16 | (g as u32) << 8 | blue);
            continue;
        }
        let len = read_prefixed(&mut r, g - 256) as usize;
        let dsym = codes[4].read(&mut r);
        let plane = read_prefixed(&mut r, dsym);
        let d = match plane {
            1 => w,
            2 => 1,
            p => {
                assert!(p > 120, "only the two nearby codes are written");
                (p - 120) as usize
            }
        };
        for _ in 0..len {
            px.push(px[px.len() - d]);
        }
    }
    assert_eq!(px.len(), w * h, "no copy runs past the end");
    if green_sub {
        for p in &mut px {
            let g = (*p >> 8) & 0xff;
            let red = ((*p >> 16) + g) & 0xff;
            let b = (*p + g) & 0xff;
            *p = (*p & 0xff00_ff00) | red << 16 | b;
        }
    }
    (w, h, px)
}

fn bitmap(width: usize, height: usize, f: impl Fn(usize, usize) -> [u8; 4]) -> Bitmap {
    let mut data = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&f(x, y));
        }
    }
    Bitmap {
        width,
        height,
        data,
    }
}

// a page-like image: flat background, repeated rows, and noisy pixels in many colours
pub(crate) fn sample(width: usize, height: usize) -> Bitmap {
    bitmap(width, height, |x, y| {
        let mut s = (x as u32).wrapping_mul(2_654_435_761) ^ (y as u32).wrapping_mul(40_503);
        s ^= s >> 13;
        s = s.wrapping_mul(0x5bd1_e995);
        match (x / 16 + y / 9) % 4 {
            0 => [255, 255, 255, 255],
            1 => [s as u8, (s >> 8) as u8, (s >> 16) as u8, 255],
            2 => [40, 90, (y * 7) as u8, 255],
            _ => [(x * 3) as u8, (x * 5) as u8, 200, 255],
        }
    })
}

fn round_trip(bm: &Bitmap) {
    let file = encode_webp(bm);
    let (w, h, px) = decode(&file);
    assert_eq!((w, h), (bm.width, bm.height));
    assert_eq!(px, argb(bm));
}

#[test]
fn round_trips_through_a_decoder() {
    round_trip(&sample(257, 131));
    round_trip(&sample(1, 1));
    round_trip(&sample(1, 300));
    round_trip(&sample(5000, 1));
    // one colour: every code but green's has one symbol, green has a literal and the copy lengths
    round_trip(&bitmap(640, 480, |_, _| [255, 255, 255, 255]));
}

#[test]
fn translucent_pixels_are_unpremultiplied() {
    let bm = bitmap(3, 1, |x, _| match x {
        0 => [0, 0, 0, 0],
        1 => [64, 32, 16, 128],
        _ => [10, 20, 30, 255],
    });
    let (_, _, px) = decode(&encode_webp(&bm));
    assert_eq!(px, vec![0, 0x80_20_40_80, 0xff_1e_14_0a]);
}

#[test]
fn flat_pages_are_small() {
    let bm = bitmap(1600, 4000, |_, y| match y {
        1000..1010 => [0, 0, 0, 255],
        _ => [255, 255, 255, 255],
    });
    let file = encode_webp(&bm);
    assert!(file.len() < 4096, "{} bytes", file.len());
    round_trip(&bm);
}

#[test]
fn prefix_codes_match_the_format() {
    for v in 1..=5000u32 {
        let (s, n, extra) = prefix(v);
        assert!(s < 40 && extra < (1 << n).max(1));
        let bytes = extra.to_le_bytes();
        let mut r = Reader {
            data: &bytes,
            pos: 0,
        };
        assert_eq!(read_prefixed(&mut r, s), v);
        assert_eq!(r.pos, n as usize);
    }
}
