//! The ALPH chunk: the alpha plane of a lossy image, raw or coded as a headless VP8L stream whose green
//! channel carries it, then optionally unfiltered.

use super::lossless;
use crate::Error;

pub(super) fn decode(chunk: &[u8], w: usize, h: usize) -> Result<Vec<u8>, Error> {
    let (&head, data) = chunk.split_first().ok_or(Error::Truncated)?;
    let method = head & 3;
    let filter = (head >> 2) & 3;
    // the pre-processing bits say levels were reduced; nothing to undo
    let pre = (head >> 4) & 3;
    if method > 1 || pre > 1 || head >> 6 != 0 {
        return Err(Error::Malformed);
    }
    let mut a: Vec<u8> = if method == 0 {
        data.get(..w * h).ok_or(Error::Truncated)?.to_vec()
    } else {
        lossless::decode_headless(data, w, h)?
            .iter()
            .map(|p| (p >> 8) as u8)
            .collect()
    };
    if filter != 0 {
        unfilter(&mut a, w, filter);
    }
    Ok(a)
}

// in place: each delta is read before its byte is overwritten, and the row above is final
fn unfilter(a: &mut [u8], w: usize, filter: u8) {
    for x in 1..w {
        a[x] = a[x].wrapping_add(a[x - 1]);
    }
    for y in 1..a.len() / w {
        let (done, rest) = a.split_at_mut(y * w);
        let prev = &done[(y - 1) * w..];
        let row = &mut rest[..w];
        match filter {
            1 => {
                row[0] = row[0].wrapping_add(prev[0]);
                for x in 1..w {
                    row[x] = row[x].wrapping_add(row[x - 1]);
                }
            }
            2 => {
                for (r, &p) in row.iter_mut().zip(prev) {
                    *r = r.wrapping_add(p);
                }
            }
            _ => {
                let (mut left, mut top_left) = (prev[0], prev[0]);
                for x in 0..w {
                    let top = prev[x];
                    let g = (i16::from(left) + i16::from(top) - i16::from(top_left)).clamp(0, 255);
                    row[x] = row[x].wrapping_add(g as u8);
                    left = row[x];
                    top_left = top;
                }
            }
        }
    }
}
