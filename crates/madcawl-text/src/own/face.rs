//! One face of a font file: its tables located, its constants and names read, and its metrics.

use super::sfnt::cff::Cff;
use super::sfnt::cmap::{self, Subtable};
use super::sfnt::glyf::{Glyf, OutlineSink};
use super::sfnt::info::{FS_USE_TYPO_METRICS, Info};
use super::sfnt::name::{self, Names};
use super::sfnt::{Bytes, Tables, table, tables};
use crate::face::Metrics;
use std::sync::Arc;

pub(crate) struct Face {
    // the whole file, shared by the faces of a collection
    pub data: Arc<[u8]>,
    pub tables: Tables,
    pub info: Info,
    cmap: Option<Subtable>,
    pub names: Names,
    /// The located `CFF2` or `CFF ` table, for a font without `glyf`.
    pub cff: Option<Cff>,
    pub metrics: Metrics,
    // ascent, descent and line gap in 1/65536 em
    extent: [i32; 3],
}

/// `v` font units in 1/65536 em, rounded half away from zero: the precision CoreText gives ascent, descent and
/// leading in.
fn fixed16(v: i32, upem: u16) -> i32 {
    let (num, den) = (2 * v.unsigned_abs() as i64 * 65536, 2 * upem as i64);
    let n = ((num + upem as i64) / den) as i32;
    if v < 0 { -n } else { n }
}

impl Face {
    /// Face `index` of the file `data`; `None` when its fixed tables are missing or malformed.
    pub fn read(data: Arc<[u8]>, index: u32) -> Option<Face> {
        let tables = tables(&data, index)?;
        let info = Info::read(&data, &tables)?;
        let cmap = cmap::choose(table(&data, tables.cmap));
        let names = name::read(table(&data, tables.name));
        let cff = match (tables.glyf, tables.cff2, tables.cff) {
            (None, Some(r), _) => Cff::read(table(&data, Some(r)), true),
            (None, None, Some(r)) => Cff::read(table(&data, Some(r)), false),
            _ => None,
        };
        let mut face = Face {
            data,
            tables,
            info,
            cmap,
            names,
            cff,
            metrics: Metrics::default(),
            extent: [0; 3],
        };
        let (a, d, g) = face.vertical();
        let upem = face.info.units_per_em;
        face.extent = [fixed16(a, upem), fixed16(d, upem), fixed16(g, upem)];
        face.metrics = face.measure();
        Some(face)
    }

    pub fn table(&self, r: Option<super::sfnt::Range>) -> Bytes<'_> {
        table(&self.data, r)
    }

    /// The family a person would name: the typographic family when the font has one.
    pub fn family(&self) -> &str {
        if self.names.typographic_family.is_empty() {
            &self.names.family
        } else {
            &self.names.typographic_family
        }
    }

    /// Whether the face belongs to `family`, by its typographic or legacy family name, ignoring ASCII case.
    pub fn in_family(&self, family: &str) -> bool {
        let n = &self.names;
        (!n.typographic_family.is_empty() && n.typographic_family.eq_ignore_ascii_case(family))
            || (!n.family.is_empty() && n.family.eq_ignore_ascii_case(family))
    }

    pub fn glyph(&self, cp: u32) -> u16 {
        match self.cmap {
            Some(sub) => cmap::glyph(self.table(self.tables.cmap), sub, cp),
            None => 0,
        }
    }

    pub fn advance(&self, glyph: u16) -> u16 {
        self.info.advance(self.table(self.tables.hmtx), glyph)
    }

    pub fn glyf(&self) -> Glyf<'_> {
        Glyf {
            glyf: self.table(self.tables.glyf),
            loca: self.table(self.tables.loca),
            long_loca: self.info.long_loca,
            num_glyphs: self.info.num_glyphs,
        }
    }

    /// Sends the outline of glyph `gid` to `sink`, from `glyf` or else from `CFF2` or `CFF `; false when the
    /// face has neither, no such glyph, or malformed data.
    pub fn outline(&self, gid: u16, sink: &mut dyn OutlineSink) -> bool {
        if self.tables.glyf.is_some() {
            return self.glyf().outline(gid, sink);
        }
        let r = self.tables.cff2.or(self.tables.cff);
        self.cff
            .as_ref()
            .is_some_and(|c| c.outline(self.table(r), gid as u32, sink))
    }

    /// `v` font units at `size` pixels, multiplied by the pixels per unit as CoreText does.
    pub fn scaled(&self, v: i32, size: f32) -> f64 {
        v as f64 * (size as f64 / self.info.units_per_em as f64)
    }

    /// Ascent and descent at `size` pixels: the 1/65536 em values in font units, then scaled as advances are.
    pub fn sized_extent(&self, size: f32) -> (f64, f64) {
        let upem = self.info.units_per_em as f64;
        let px = |n: i32| n as f64 / 65536.0 * upem * (size as f64 / upem);
        (px(self.extent[0]), px(self.extent[1]))
    }

    /// Ascent, descent (positive below the baseline) and line gap in font units: `OS/2`'s typographic values
    /// when the font asks for them to be used, otherwise `hhea`'s.
    pub fn vertical(&self) -> (i32, i32, i32) {
        match self.info.os2 {
            Some(o) if o.fs_selection & FS_USE_TYPO_METRICS != 0 => (
                o.typo_ascender as i32,
                -(o.typo_descender as i32),
                o.typo_line_gap as i32,
            ),
            _ => (
                self.info.hhea_ascender as i32,
                -(self.info.hhea_descender as i32),
                self.info.hhea_line_gap as i32,
            ),
        }
    }

    // the top of the outline of the glyph for `cp`: its recorded bounding box in `glyf`, the highest point of
    // its outline (control points included) in `CFF`
    fn glyph_top(&self, cp: u32) -> Option<i32> {
        match self.glyph(cp) {
            0 => None,
            g if self.tables.glyf.is_some() => self.glyf().bbox(g).map(|b| b[3] as i32),
            g => {
                let mut top = Top(None);
                if self.outline(g, &mut top) {
                    top.0
                } else {
                    None
                }
            }
        }
    }

    // halfway between the tops of a flat and a round letter, rounded down, as CoreText measures x and cap
    // height without the OS/2 values; one of them alone when the other is missing
    fn letter_height(&self, flat: char, round: char) -> i32 {
        match (self.glyph_top(flat as u32), self.glyph_top(round as u32)) {
            (Some(a), Some(b)) => (a + b).div_euclid(2),
            (a, b) => a.or(b).unwrap_or(0),
        }
    }

    fn measure(&self) -> Metrics {
        let upem = self.info.units_per_em as f64;
        let em = |v: i32| (v as f64 / upem) as f32;
        let fixed = |n: i32| n as f32 / 65536.0;
        let os2 = self.info.os2.unwrap_or_default();
        // CoreText takes any value OS/2 version 2 and later gives but 0, negative ones included
        let x_height = match os2.x_height {
            h if h != 0 => h as i32,
            _ => self.letter_height('x', 'o'),
        };
        let cap_height = match os2.cap_height {
            h if h != 0 => h as i32,
            _ => self.letter_height('H', 'O'),
        };
        Metrics {
            ascent: fixed(self.extent[0]),
            descent: fixed(self.extent[1]),
            leading: fixed(self.extent[2]),
            x_height: em(x_height),
            cap_height: em(cap_height),
            underline_position: em(self.info.underline_position as i32),
            underline_thickness: em(self.info.underline_thickness as i32),
            units_per_em: self.info.units_per_em as u32,
        }
    }
}

// the highest point of an outline, rounded down to a font unit
struct Top(Option<i32>);

impl Top {
    fn at(&mut self, y: f32) {
        let y = y.floor() as i32;
        self.0 = Some(self.0.map_or(y, |t| t.max(y)));
    }
}

impl OutlineSink for Top {
    fn move_to(&mut self, _: f32, y: f32) {
        self.at(y);
    }
    fn line_to(&mut self, _: f32, y: f32) {
        self.at(y);
    }
    fn quad_to(&mut self, _: f32, cy: f32, _: f32, y: f32) {
        self.at(cy);
        self.at(y);
    }
    fn cubic_to(&mut self, _: f32, ay: f32, _: f32, by: f32, _: f32, y: f32) {
        self.at(ay);
        self.at(by);
        self.at(y);
    }
    fn close(&mut self) {}
}
