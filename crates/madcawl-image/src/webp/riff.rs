//! The RIFF container: a simple lossy or lossless file, or an extended one (VP8X) with an alpha chunk,
//! metadata to skip, or animation frames of which the first is taken.

use super::{lossless, lossy};
use crate::Error;

pub(super) enum Stream<'a> {
    Lossy {
        vp8: &'a [u8],
        alpha: Option<&'a [u8]>,
    },
    Lossless(&'a [u8]),
}

/// The image to decode and where it sits on the canvas.
pub(super) struct Webp<'a> {
    pub canvas: (u32, u32),
    pub x: u32,
    pub y: u32,
    pub stream: Stream<'a>,
}

const ANIMATION: u8 = 0x02;

fn le24(b: &[u8]) -> u32 {
    u32::from(b[0]) | u32::from(b[1]) << 8 | u32::from(b[2]) << 16
}

fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// The canvas size from the first chunk's header alone, so it works on the start of a file.
pub(super) fn size(bytes: &[u8]) -> Result<(u32, u32), Error> {
    let head = bytes.get(12..20).ok_or(Error::Truncated)?;
    let data = &bytes[20..];
    match &head[..4] {
        b"VP8X" => {
            let p = data.get(..10).ok_or(Error::Truncated)?;
            Ok((le24(&p[4..]) + 1, le24(&p[7..]) + 1))
        }
        b"VP8 " => lossy::size(data),
        b"VP8L" => lossless::size(data),
        _ => Err(Error::Malformed),
    }
}

pub(super) fn parse(bytes: &[u8]) -> Result<Webp<'_>, Error> {
    let riff = le32(&bytes[4..8]) as usize;
    if riff < 12 {
        return Err(Error::Malformed);
    }
    let end = riff.checked_add(8).ok_or(Error::Malformed)?;
    let body = bytes.get(12..end).ok_or(Error::Truncated)?;
    let mut chunks = Chunks { rest: body };
    let (tag, payload) = chunks.next().ok_or(Error::Malformed)??;
    match &tag {
        b"VP8 " => still(Stream::Lossy {
            vp8: payload,
            alpha: None,
        }),
        b"VP8L" => still(Stream::Lossless(payload)),
        b"VP8X" => {
            if payload.len() != 10 {
                return Err(Error::Malformed);
            }
            let canvas = (le24(&payload[4..]) + 1, le24(&payload[7..]) + 1);
            if payload[0] & ANIMATION != 0 {
                return first_frame(chunks, canvas);
            }
            let stream = stream(chunks)?;
            if dims(&stream)? != canvas {
                return Err(Error::Malformed);
            }
            Ok(Webp {
                canvas,
                x: 0,
                y: 0,
                stream,
            })
        }
        _ => Err(Error::Malformed),
    }
}

fn still(stream: Stream<'_>) -> Result<Webp<'_>, Error> {
    Ok(Webp {
        canvas: dims(&stream)?,
        x: 0,
        y: 0,
        stream,
    })
}

fn dims(s: &Stream) -> Result<(u32, u32), Error> {
    match s {
        Stream::Lossy { vp8, .. } => lossy::size(vp8),
        Stream::Lossless(d) => lossless::size(d),
    }
}

// the first ANMF chunk: offsets halved, size, duration and flags, then its own chunks
fn first_frame(chunks: Chunks<'_>, canvas: (u32, u32)) -> Result<Webp<'_>, Error> {
    for c in chunks {
        let (tag, p) = c?;
        if &tag != b"ANMF" {
            continue;
        }
        let h = p.get(..16).ok_or(Error::Malformed)?;
        let (x, y) = (le24(h) * 2, le24(&h[3..]) * 2);
        let size = (le24(&h[6..]) + 1, le24(&h[9..]) + 1);
        let stream = stream(Chunks { rest: &p[16..] })?;
        if dims(&stream)? != size || x + size.0 > canvas.0 || y + size.1 > canvas.1 {
            return Err(Error::Malformed);
        }
        return Ok(Webp {
            canvas,
            x,
            y,
            stream,
        });
    }
    Err(Error::Malformed)
}

// an ALPH chunk if any, then the VP8 or VP8L chunk; other chunks are skipped
fn stream(chunks: Chunks<'_>) -> Result<Stream<'_>, Error> {
    let mut alpha = None;
    for c in chunks {
        let (tag, p) = c?;
        match &tag {
            b"ALPH" => alpha = Some(p),
            b"VP8 " => return Ok(Stream::Lossy { vp8: p, alpha }),
            b"VP8L" => return Ok(Stream::Lossless(p)),
            _ => {}
        }
    }
    Err(Error::Malformed)
}

struct Chunks<'a> {
    rest: &'a [u8],
}

impl<'a> Iterator for Chunks<'a> {
    type Item = Result<([u8; 4], &'a [u8]), Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let rest = std::mem::take(&mut self.rest);
        let Some(head) = rest.get(..8) else {
            return Some(Err(Error::Malformed));
        };
        let n = le32(&head[4..]) as usize;
        let end = n.checked_add(8);
        let Some(payload) = end.and_then(|e| rest.get(8..e)) else {
            return Some(Err(Error::Malformed));
        };
        // chunks are padded to an even size; a missing final pad byte is tolerated
        let padded = end.and_then(|e| e.checked_add(n & 1));
        self.rest = padded.and_then(|p| rest.get(p..)).unwrap_or(&[]);
        Some(Ok(([head[0], head[1], head[2], head[3]], payload)))
    }
}
