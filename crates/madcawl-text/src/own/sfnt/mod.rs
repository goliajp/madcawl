//! Reading sfnt font files (TrueType and OpenType, single fonts and collections). Font files are untrusted:
//! every read is bounds-checked and a malformed table reads as absent, never as a panic.

pub(crate) mod cff;
pub(crate) mod cmap;
pub(crate) mod glyf;
pub(crate) mod info;
pub(crate) mod name;

#[cfg(test)]
pub(crate) mod build;
#[cfg(test)]
pub(crate) mod tests;

/// Big-endian reads over a byte slice; a read out of range gives `None`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bytes<'a>(pub &'a [u8]);

impl<'a> Bytes<'a> {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn u8(&self, at: usize) -> Option<u8> {
        self.0.get(at).copied()
    }

    pub fn u16(&self, at: usize) -> Option<u16> {
        let b = self.0.get(at..at.checked_add(2)?)?;
        Some(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn i16(&self, at: usize) -> Option<i16> {
        self.u16(at).map(|v| v as i16)
    }

    pub fn u32(&self, at: usize) -> Option<u32> {
        let b = self.0.get(at..at.checked_add(4)?)?;
        Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// The `len` bytes at `at`.
    pub fn slice(&self, at: usize, len: usize) -> Option<Bytes<'a>> {
        self.0.get(at..at.checked_add(len)?).map(Bytes)
    }

    /// The bytes from `at` to the end.
    pub fn from(&self, at: usize) -> Option<Bytes<'a>> {
        self.0.get(at..).map(Bytes)
    }
}

/// Where a table lies in the file.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Range {
    pub off: u32,
    pub len: u32,
}

/// The tables of one font that are read here, located once when the font is added.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tables {
    pub cmap: Option<Range>,
    pub head: Option<Range>,
    pub hhea: Option<Range>,
    pub hmtx: Option<Range>,
    pub maxp: Option<Range>,
    pub os2: Option<Range>,
    pub name: Option<Range>,
    pub post: Option<Range>,
    pub glyf: Option<Range>,
    pub loca: Option<Range>,
    pub cff: Option<Range>,
    pub cff2: Option<Range>,
    pub gsub: Option<Range>,
    pub gpos: Option<Range>,
    pub gdef: Option<Range>,
    pub kern: Option<Range>,
    /// Apple's own shaping tables, which are not read here: located only to tell fonts that shape through them.
    pub morx: Option<Range>,
    pub kerx: Option<Range>,
}

const TTCF: u32 = u32::from_be_bytes(*b"ttcf");
// faces read from one collection at most
const MAX_FACES: u32 = 256;
const MAX_TABLES: u16 = 512;

/// How many fonts the file holds: the count in a collection's header, 1 for a single font, 0 for neither.
pub(crate) fn face_count(data: &[u8]) -> u32 {
    let b = Bytes(data);
    match b.u32(0) {
        Some(TTCF) => b.u32(8).unwrap_or(0).min(MAX_FACES),
        Some(0x0001_0000 | 0x4F54_544F | 0x7472_7565) => 1,
        _ => 0,
    }
}

/// The tables of font `index` in the file (0 for a single font).
pub(crate) fn tables(data: &[u8], index: u32) -> Option<Tables> {
    let b = Bytes(data);
    let start = if b.u32(0)? == TTCF {
        if index >= face_count(data) {
            return None;
        }
        b.u32(12 + 4 * index as usize)? as usize
    } else if index == 0 {
        0
    } else {
        return None;
    };
    if !matches!(b.u32(start)?, 0x0001_0000 | 0x4F54_544F | 0x7472_7565) {
        return None;
    }
    let count = b.u16(start + 4)?.min(MAX_TABLES);
    let mut t = Tables::default();
    for k in 0..count as usize {
        let rec = start + 12 + 16 * k;
        let tag = b.u32(rec)?.to_be_bytes();
        let (off, len) = (b.u32(rec + 8)?, b.u32(rec + 12)?);
        // a table that does not lie within the file is not there
        if (off as usize).checked_add(len as usize)? > data.len() {
            continue;
        }
        let r = Some(Range { off, len });
        match &tag {
            b"cmap" => t.cmap = r,
            b"head" => t.head = r,
            b"hhea" => t.hhea = r,
            b"hmtx" => t.hmtx = r,
            b"maxp" => t.maxp = r,
            b"OS/2" => t.os2 = r,
            b"name" => t.name = r,
            b"post" => t.post = r,
            b"glyf" => t.glyf = r,
            b"loca" => t.loca = r,
            b"CFF " => t.cff = r,
            b"CFF2" => t.cff2 = r,
            b"GSUB" => t.gsub = r,
            b"GPOS" => t.gpos = r,
            b"GDEF" => t.gdef = r,
            b"kern" => t.kern = r,
            b"morx" => t.morx = r,
            b"kerx" => t.kerx = r,
            _ => {}
        }
    }
    Some(t)
}

/// The bytes of a table located by [`tables`]; empty when absent.
pub(crate) fn table<'a>(data: &'a [u8], r: Option<Range>) -> Bytes<'a> {
    r.and_then(|r| Bytes(data).slice(r.off as usize, r.len as usize))
        .unwrap_or(Bytes(&[]))
}
