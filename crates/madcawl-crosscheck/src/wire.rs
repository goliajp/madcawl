//! A dump as bytes, so that a build of one implementation can hand its pages to a judge in another
//! process: little-endian numbers, lengths before lists and strings.

use std::io::{self, Read, Write};

use crate::model::{IRect, Kind, Page, Para, Rec};

const MAGIC: u32 = 0x4d43_5843;
const HEAD: u32 = 0x4d43_5848;
// the longest list or string read: a guard against a stream out of step, not a limit on pages
const MAX_LEN: u64 = 1 << 30;

struct W<'a>(&'a mut dyn Write);

impl W<'_> {
    fn u32(&mut self, v: u32) -> io::Result<()> {
        self.0.write_all(&v.to_le_bytes())
    }
    fn u64(&mut self, v: u64) -> io::Result<()> {
        self.0.write_all(&v.to_le_bytes())
    }
    fn f32(&mut self, v: f32) -> io::Result<()> {
        self.0.write_all(&v.to_le_bytes())
    }
    fn bytes(&mut self, b: &[u8]) -> io::Result<()> {
        self.u64(b.len() as u64)?;
        self.0.write_all(b)
    }
    fn rect(&mut self, r: &IRect) -> io::Result<()> {
        for v in [r.x0, r.y0, r.x1, r.y1] {
            self.u32(v as u32)?;
        }
        Ok(())
    }
}

struct R<'a>(&'a mut dyn Read);

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

impl R<'_> {
    fn u32(&mut self) -> io::Result<u32> {
        let mut b = [0; 4];
        self.0.read_exact(&mut b)?;
        Ok(u32::from_le_bytes(b))
    }
    fn u64(&mut self) -> io::Result<u64> {
        let mut b = [0; 8];
        self.0.read_exact(&mut b)?;
        Ok(u64::from_le_bytes(b))
    }
    fn f32(&mut self) -> io::Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }
    fn len(&mut self) -> io::Result<usize> {
        let n = self.u64()?;
        if n > MAX_LEN {
            return Err(bad("a length out of range"));
        }
        Ok(n as usize)
    }
    fn bytes(&mut self) -> io::Result<Vec<u8>> {
        let n = self.len()?;
        let mut v = vec![0; n];
        self.0.read_exact(&mut v)?;
        Ok(v)
    }
    fn string(&mut self) -> io::Result<String> {
        String::from_utf8(self.bytes()?).map_err(|_| bad("a string that is not UTF-8"))
    }
    fn rect(&mut self) -> io::Result<IRect> {
        Ok(IRect {
            x0: self.u32()? as i32,
            y0: self.u32()? as i32,
            x1: self.u32()? as i32,
            y1: self.u32()? as i32,
        })
    }
}

/// What a dump stream starts with: whether the build draws with the own implementation, and the system
/// it runs on.
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub own: bool,
    pub system: String,
}

pub fn write_head(h: &Head, out: &mut dyn Write) -> io::Result<()> {
    let mut w = W(out);
    w.u32(HEAD)?;
    w.u32(u32::from(h.own))?;
    w.bytes(h.system.as_bytes())?;
    w.0.flush()
}

pub fn read_head(input: &mut dyn Read) -> io::Result<Head> {
    let mut r = R(input);
    if r.u32()? != HEAD {
        return Err(bad("not a dump stream"));
    }
    let own = match r.u32()? {
        0 => false,
        1 => true,
        _ => return Err(bad("a build of no known kind")),
    };
    Ok(Head {
        own,
        system: r.string()?,
    })
}

/// Writes `p` to `out`.
pub fn write_page(p: &Page, out: &mut dyn Write) -> io::Result<()> {
    let mut w = W(out);
    w.u32(MAGIC)?;
    w.bytes(p.error.as_deref().unwrap_or("").as_bytes())?;
    w.u32(u32::from(p.error.is_some()))?;
    w.f32(p.scale)?;
    w.f32(p.height)?;
    w.u64(p.recs.len() as u64)?;
    for r in &p.recs {
        let kind = match r.kind {
            Kind::Box => 0,
            Kind::Line => 1,
            Kind::Text => 2,
        };
        w.u32(kind | (u32::from(r.depth) << 8) | (u32::from(r.fit) << 24))?;
        w.u32(r.node)?;
        w.u32(r.para)?;
        w.u32(r.segs.0)?;
        w.u32(r.segs.1)?;
        for v in r.rect {
            w.f32(v)?;
        }
    }
    w.u64(p.paras.len() as u64)?;
    for q in &p.paras {
        w.u32(q.id)?;
        w.bytes(q.faces.as_bytes())?;
        w.u64(q.glyphs)?;
    }
    for list in [&p.ink, &p.nontext] {
        w.u64(list.len() as u64)?;
        for r in list.iter() {
            w.rect(r)?;
        }
    }
    w.u64(p.width_px as u64)?;
    w.u64(p.height_px as u64)?;
    w.bytes(&p.bitmap)?;
    w.bytes(&p.text)?;
    w.0.flush()
}

/// Reads a page [`write_page`] wrote.
pub fn read_page(input: &mut dyn Read) -> io::Result<Page> {
    let mut r = R(input);
    if r.u32()? != MAGIC {
        return Err(bad("not a page dump"));
    }
    let error = r.string()?;
    let error = (r.u32()? != 0).then_some(error);
    let scale = r.f32()?;
    let height = r.f32()?;
    let n = r.len()?;
    let mut recs = Vec::with_capacity(n.min(1 << 16));
    for _ in 0..n {
        let k = r.u32()?;
        let kind = match k & 0xff {
            0 => Kind::Box,
            1 => Kind::Line,
            2 => Kind::Text,
            _ => return Err(bad("a fragment of no known kind")),
        };
        let node = r.u32()?;
        let para = r.u32()?;
        let segs = (r.u32()?, r.u32()?);
        let rect = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
        recs.push(Rec {
            kind,
            depth: (k >> 8) as u16,
            fit: (k >> 24) as u8,
            node,
            para,
            segs,
            rect,
        });
    }
    let n = r.len()?;
    let mut paras = Vec::with_capacity(n.min(1 << 16));
    for _ in 0..n {
        paras.push(Para {
            id: r.u32()?,
            faces: r.string()?,
            glyphs: r.u64()?,
        });
    }
    let mut lists = [Vec::new(), Vec::new()];
    for list in &mut lists {
        let n = r.len()?;
        for _ in 0..n {
            list.push(r.rect()?);
        }
    }
    let [ink, nontext] = lists;
    let width_px = r.len()?;
    let height_px = r.len()?;
    let bitmap = r.bytes()?;
    let text = r.bytes()?;
    if error.is_none()
        && (bitmap.len() != width_px * height_px * 4 || text.len() != width_px * height_px)
    {
        return Err(bad("pixels that do not fill the page"));
    }
    Ok(Page {
        error,
        scale,
        height,
        recs,
        paras,
        ink,
        nontext,
        width_px,
        height_px,
        bitmap,
        text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_reads_back_as_written() {
        let p = Page {
            error: None,
            scale: 2.0,
            height: 612.5,
            recs: vec![Rec {
                kind: Kind::Text,
                depth: 3,
                node: 7,
                para: 2,
                segs: (1, 4),
                rect: [1.0, 2.5, 30.0, 18.0],
                fit: 3,
            }],
            paras: vec![Para {
                id: 2,
                faces: "Times-Roman".into(),
                glyphs: 99,
            }],
            ink: vec![IRect {
                x0: -1,
                y0: 2,
                x1: 3,
                y1: 4,
            }],
            nontext: vec![],
            width_px: 2,
            height_px: 1,
            bitmap: vec![1, 2, 3, 4, 5, 6, 7, 8],
            text: vec![0, 255],
        };
        let mut buf = Vec::new();
        let head = Head {
            own: true,
            system: "macOS 27.2 (27C5)".into(),
        };
        write_head(&head, &mut buf).unwrap();
        write_page(&p, &mut buf).unwrap();
        write_page(
            &Page {
                error: Some("no file".into()),
                recs: vec![],
                ..p.clone()
            },
            &mut buf,
        )
        .unwrap();
        let mut rd = &buf[..];
        assert_eq!(read_head(&mut rd).unwrap(), head);
        assert_eq!(read_page(&mut rd).unwrap(), p);
        let e = read_page(&mut rd).unwrap();
        assert_eq!(e.error.as_deref(), Some("no file"));
        assert_eq!(e.recs, []);
        assert!(read_page(&mut rd).is_err(), "nothing left");
    }
}
