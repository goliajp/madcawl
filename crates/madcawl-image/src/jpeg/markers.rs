//! marker segments: finding markers, and parsing the frame, scan and table segments

use super::huffman::Spec;
use crate::Error;

/// Zigzag position to natural (row-major) position, with 16 extra entries so a corrupt run length that
/// overshoots coefficient 63 lands on 63 instead of out of bounds, as libjpeg does.
pub(super) const NATURAL: [usize; 80] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14,
    21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53,
    60, 61, 54, 47, 55, 62, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63,
];

/// The next marker at or after `pos`: its code, the index of its 0xff, and the index after it. Bytes that
/// are not a marker are skipped, as libjpeg skips them with a warning.
pub(super) fn find(bytes: &[u8], mut pos: usize) -> Option<(u8, usize, usize)> {
    while pos + 1 < bytes.len() {
        if bytes[pos] != 0xff {
            pos += 1;
            continue;
        }
        let mut q = pos + 1;
        while q < bytes.len() && bytes[q] == 0xff {
            q += 1;
        }
        match bytes.get(q) {
            None => return None,
            Some(0) => pos = q + 1,
            Some(&m) => return Some((m, q - 1, q + 1)),
        }
    }
    None
}

/// A marker segment's payload (after the length field) and the index after it.
pub(super) fn segment(bytes: &[u8], at: usize) -> Result<(&[u8], usize), Error> {
    let len = match bytes.get(at..at + 2) {
        Some(l) => usize::from(u16::from_be_bytes([l[0], l[1]])),
        None => return Err(Error::Truncated),
    };
    if len < 2 {
        return Err(Error::Malformed);
    }
    let end = at + len;
    match bytes.get(at + 2..end) {
        Some(data) => Ok((data, end)),
        None => Err(Error::Truncated),
    }
}

/// Whether a marker code starts a frame (SOF0..SOF15 less DHT, JPG and DAC).
pub(super) fn is_sof(m: u8) -> bool {
    (0xc0..=0xcf).contains(&m) && m != 0xc4 && m != 0xc8 && m != 0xcc
}

pub(super) struct Component {
    pub id: u8,
    pub h: usize,
    pub v: usize,
    pub tq: usize,
    /// latched from `tq` at the first scan that includes the component, natural order
    pub quant: Option<[u16; 64]>,
    /// samples across and down, before upsampling
    pub w: usize,
    pub rows: usize,
    /// blocks across and down as stored, padded to whole MCUs
    pub bw: usize,
    pub bh: usize,
    /// blocks of `bw` across, from block row `row0` down: the whole component, or while a sequential scan
    /// is rendered as it is decoded, the block rows of one MCU row
    pub coefs: Vec<[i16; 64]>,
    pub row0: usize,
}

impl Component {
    /// Blocks across and down that hold samples, the extent of a scan of this component alone.
    pub fn used_blocks(&self) -> (usize, usize) {
        (self.w.div_ceil(8), self.rows.div_ceil(8))
    }
}

pub(super) struct Frame {
    pub progressive: bool,
    pub width: usize,
    pub height: usize,
    pub comps: Vec<Component>,
    pub hmax: usize,
    pub vmax: usize,
    pub mcux: usize,
    pub mcuy: usize,
}

/// A frame header. Only 8-bit precision with one, three or four components is decoded.
pub(super) fn frame(data: &[u8], progressive: bool) -> Result<Frame, Error> {
    if data.len() < 6 {
        return Err(Error::Malformed);
    }
    if data[0] != 8 {
        return Err(Error::Unsupported);
    }
    let height = usize::from(u16::from_be_bytes([data[1], data[2]]));
    let width = usize::from(u16::from_be_bytes([data[3], data[4]]));
    let n = usize::from(data[5]);
    if n == 0 || data.len() < 6 + 3 * n {
        return Err(Error::Malformed);
    }
    if !matches!(n, 1 | 3 | 4) {
        return Err(Error::Unsupported);
    }
    if width == 0 || height == 0 {
        return Err(Error::Malformed);
    }
    let mut comps = Vec::with_capacity(n);
    for c in data[6..6 + 3 * n].as_chunks::<3>().0 {
        let (h, v, tq) = (usize::from(c[1] >> 4), usize::from(c[1] & 15), usize::from(c[2]));
        if !(1..=4).contains(&h) || !(1..=4).contains(&v) || tq > 3 {
            return Err(Error::Malformed);
        }
        comps.push(Component {
            id: c[0],
            h,
            v,
            tq,
            quant: None,
            w: 0,
            rows: 0,
            bw: 0,
            bh: 0,
            coefs: Vec::new(),
            row0: 0,
        });
    }
    let hmax = comps.iter().map(|c| c.h).max().unwrap_or(1);
    let vmax = comps.iter().map(|c| c.v).max().unwrap_or(1);
    let (mcux, mcuy) = (width.div_ceil(8 * hmax), height.div_ceil(8 * vmax));
    for c in &mut comps {
        c.w = (width * c.h).div_ceil(hmax);
        c.rows = (height * c.v).div_ceil(vmax);
        c.bw = mcux * c.h;
        c.bh = mcuy * c.v;
    }
    Ok(Frame {
        progressive,
        width,
        height,
        comps,
        hmax,
        vmax,
        mcux,
        mcuy,
    })
}

/// Allocates the coefficient blocks, of the whole image or, for a sequential frame decoded in one scan,
/// of one MCU row; called once the size has passed `Limits`.
pub(super) fn allocate(f: &mut Frame, one_row: bool) {
    let single = f.comps.len() == 1;
    for c in &mut f.comps {
        let rows = match (one_row, single) {
            (false, _) => c.bh,
            (true, true) => 1,
            (true, false) => c.v,
        };
        c.coefs = vec![[0; 64]; c.bw * rows];
    }
}

/// One DQT segment, which may define several tables; stored in natural order.
pub(super) fn dqt(mut data: &[u8], tables: &mut [Option<[u16; 64]>; 4]) -> Result<(), Error> {
    while let Some((&pt, rest)) = data.split_first() {
        let (wide, t) = (pt >> 4, usize::from(pt & 15));
        let size = match wide {
            0 => 64,
            1 => 128,
            _ => return Err(Error::Malformed),
        };
        if t > 3 || rest.len() < size {
            return Err(Error::Malformed);
        }
        let mut q = [0u16; 64];
        for (i, &nat) in NATURAL[..64].iter().enumerate() {
            q[nat] = if wide == 1 {
                u16::from_be_bytes([rest[2 * i], rest[2 * i + 1]])
            } else {
                u16::from(rest[i])
            };
        }
        tables[t] = Some(q);
        data = &rest[size..];
    }
    Ok(())
}

/// One DHT segment, which may define several tables; the codes are checked when a scan uses a table.
pub(super) fn dht(mut data: &[u8], dc: &mut [Option<Spec>; 4], ac: &mut [Option<Spec>; 4]) -> Result<(), Error> {
    while let Some((&tc, rest)) = data.split_first() {
        let (class, t) = (tc >> 4, usize::from(tc & 15));
        if class > 1 || t > 3 || rest.len() < 16 {
            return Err(Error::Malformed);
        }
        let mut counts = [0u8; 16];
        counts.copy_from_slice(&rest[..16]);
        let total: usize = counts.iter().map(|&c| usize::from(c)).sum();
        if total > 256 || rest.len() < 16 + total {
            return Err(Error::Malformed);
        }
        let table = Spec {
            counts,
            values: rest[16..16 + total].to_vec(),
        };
        if class == 0 {
            dc[t] = Some(table);
        } else {
            ac[t] = Some(table);
        }
        data = &rest[16 + total..];
    }
    Ok(())
}

pub(super) struct ScanComp {
    /// index into the frame's components
    pub ci: usize,
    pub td: usize,
    pub ta: usize,
}

pub(super) struct Scan {
    pub comps: Vec<ScanComp>,
    pub ss: usize,
    pub se: usize,
    pub ah: u8,
    pub al: u8,
}

/// A scan header, its components matched to the frame's.
pub(super) fn sos(data: &[u8], f: &Frame) -> Result<Scan, Error> {
    let n = usize::from(*data.first().ok_or(Error::Malformed)?);
    if !(1..=4).contains(&n) || data.len() < 4 + 2 * n {
        return Err(Error::Malformed);
    }
    let mut comps: Vec<ScanComp> = Vec::with_capacity(n);
    for c in data[1..1 + 2 * n].as_chunks::<2>().0 {
        // ids are matched to the first component not already in the scan, so a file that repeats an id
        // still maps each scan component to a distinct frame component
        let ci = (0..f.comps.len())
            .find(|&i| f.comps[i].id == c[0] && !comps.iter().any(|s| s.ci == i))
            .ok_or(Error::Malformed)?;
        let (td, ta) = (usize::from(c[1] >> 4), usize::from(c[1] & 15));
        if td > 3 || ta > 3 {
            return Err(Error::Malformed);
        }
        comps.push(ScanComp { ci, td, ta });
    }
    let p = &data[1 + 2 * n..];
    Ok(Scan {
        comps,
        ss: usize::from(p[0]),
        se: usize::from(p[1]),
        ah: p[2] >> 4,
        al: p[2] & 15,
    })
}

/// The color transform byte of an Adobe APP14 segment.
pub(super) fn adobe_transform(data: &[u8]) -> Option<u8> {
    if data.len() >= 12 && data.starts_with(b"Adobe") {
        Some(data[11])
    } else {
        None
    }
}

/// Whether an APP0 segment is JFIF: libjpeg counts it only when the payload has the 14 bytes of the header.
pub(super) fn is_jfif(data: &[u8]) -> bool {
    data.len() >= 14 && data.starts_with(b"JFIF\0")
}
