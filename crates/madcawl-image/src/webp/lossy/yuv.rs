//! YUV 4:2:0 to RGB as libwebp does it: "fancy" upsampling, each chroma sample weighted 9:3:3:1 between
//! its four nearest neighbours, and the BT.601 conversion in 14-bit fixed point (`VP8YUVToR` and
//! friends: products taken as `(v * c) >> 8`, the sum clipped and shifted down by 6).

fn mult_hi(v: i32, c: i32) -> i32 {
    (v * c) >> 8
}

fn clip8(v: i32) -> u8 {
    if v & !((256 << 6) - 1) == 0 {
        (v >> 6) as u8
    } else if v < 0 {
        0
    } else {
        255
    }
}

fn rgb(y: u8, u: u32, v: u32) -> [u8; 3] {
    let (y, u, v) = (i32::from(y), u as i32, v as i32);
    let yy = mult_hi(y, 19077);
    [
        clip8(yy + mult_hi(v, 26149) - 14234),
        clip8(yy - mult_hi(u, 6419) - mult_hi(v, 13320) + 8708),
        clip8(yy + mult_hi(u, 33050) - 17685),
    ]
}

fn put(out: &mut [u8], x: usize, y: u8, uv: u32) {
    let [r, g, b] = rgb(y, uv & 0xff, (uv >> 16) & 0xff);
    out[x * 4..x * 4 + 4].copy_from_slice(&[r, g, b, 255]);
}

pub(super) struct Rows<'a> {
    pub y: &'a [u8],
    pub u: &'a [u8],
    pub v: &'a [u8],
}

/// Two output rows from their luma rows and the chroma rows above (`top`) and below (`cur`) them;
/// u and v are processed together, packed as `u | v << 16`, as libwebp does.
fn pair(
    top_y: &[u8],
    bottom_y: Option<&[u8]>,
    top: (&[u8], &[u8]),
    cur: (&[u8], &[u8]),
    out: (&mut [u8], Option<&mut [u8]>),
    len: usize,
) {
    let load = |p: (&[u8], &[u8]), x: usize| u32::from(p.0[x]) | u32::from(p.1[x]) << 16;
    let (top_out, mut bottom_out) = out;
    let mut tl = load(top, 0);
    let mut l = load(cur, 0);
    put(top_out, 0, top_y[0], (3 * tl + l + 0x00020002) >> 2);
    if let (Some(by), Some(bo)) = (bottom_y, bottom_out.as_deref_mut()) {
        put(bo, 0, by[0], (3 * l + tl + 0x00020002) >> 2);
    }
    for x in 1..=(len - 1) >> 1 {
        let t = load(top, x);
        let uv = load(cur, x);
        let avg = tl + t + l + uv + 0x00080008;
        let diag_12 = (avg + 2 * (t + l)) >> 3;
        let diag_03 = (avg + 2 * (tl + uv)) >> 3;
        put(top_out, 2 * x - 1, top_y[2 * x - 1], (diag_12 + tl) >> 1);
        put(top_out, 2 * x, top_y[2 * x], (diag_03 + t) >> 1);
        if let (Some(by), Some(bo)) = (bottom_y, bottom_out.as_deref_mut()) {
            put(bo, 2 * x - 1, by[2 * x - 1], (diag_03 + l) >> 1);
            put(bo, 2 * x, by[2 * x], (diag_12 + uv) >> 1);
        }
        tl = t;
        l = uv;
    }
    if len & 1 == 0 {
        put(
            top_out,
            len - 1,
            top_y[len - 1],
            (3 * tl + l + 0x00020002) >> 2,
        );
        if let (Some(by), Some(bo)) = (bottom_y, bottom_out) {
            put(bo, len - 1, by[len - 1], (3 * l + tl + 0x00020002) >> 2);
        }
    }
}

/// The `w` by `h` RGBA image of planes with strides `ys` and `uvs`, into rows of `out` `stride` bytes
/// apart.
pub(super) fn to_rgba(
    p: &Rows,
    ys: usize,
    uvs: usize,
    (w, h): (usize, usize),
    out: &mut [u8],
    stride: usize,
) {
    let row = w * 4;
    let yrow = |r: usize| &p.y[r * ys..r * ys + w];
    let uvrow = |r: usize| (&p.u[r * uvs..], &p.v[r * uvs..]);
    pair(
        yrow(0),
        None,
        uvrow(0),
        uvrow(0),
        (&mut out[..row], None),
        w,
    );
    let mut y = 1;
    while y + 1 < h {
        let (a, b) = out[y * stride..].split_at_mut(stride);
        let c = y / 2;
        pair(
            yrow(y),
            Some(yrow(y + 1)),
            uvrow(c),
            uvrow(c + 1),
            (&mut a[..row], Some(&mut b[..row])),
            w,
        );
        y += 2;
    }
    if y < h {
        let c = y / 2;
        pair(
            yrow(y),
            None,
            uvrow(c),
            uvrow(c),
            (&mut out[y * stride..][..row], None),
            w,
        );
    }
}
