//! The per-font constants of `head`, `hhea`, `maxp`, `OS/2` and `post`, and horizontal advances from `hmtx`.

use super::{Bytes, Tables, table};

/// What the fixed tables say about a font, read once when it is added.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Info {
    pub units_per_em: u16,
    /// `head.indexToLocFormat`: true for 32-bit `loca` offsets.
    pub long_loca: bool,
    pub mac_style: u16,
    pub num_glyphs: u16,
    pub num_h_metrics: u16,
    pub hhea_ascender: i16,
    pub hhea_descender: i16,
    pub hhea_line_gap: i16,
    pub os2: Option<Os2>,
    pub underline_position: i16,
    pub underline_thickness: i16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Os2 {
    pub version: u16,
    pub weight_class: u16,
    pub width_class: u16,
    pub fs_selection: u16,
    pub typo_ascender: i16,
    pub typo_descender: i16,
    pub typo_line_gap: i16,
    pub win_ascent: u16,
    pub win_descent: u16,
    /// 0 when the table is older than version 2.
    pub x_height: i16,
    pub cap_height: i16,
}

/// `OS/2.fsSelection` bits.
pub(crate) const FS_ITALIC: u16 = 1;
pub(crate) const FS_BOLD: u16 = 1 << 5;
pub(crate) const FS_USE_TYPO_METRICS: u16 = 1 << 7;
pub(crate) const FS_OBLIQUE: u16 = 1 << 9;
/// `head.macStyle` bits.
pub(crate) const MAC_BOLD: u16 = 1;
pub(crate) const MAC_ITALIC: u16 = 2;

impl Info {
    /// The constants of a font whose tables are `t`; `None` without a usable `head`, `hhea` or `maxp`.
    pub fn read(data: &[u8], t: &Tables) -> Option<Info> {
        let head = table(data, t.head);
        let hhea = table(data, t.hhea);
        let maxp = table(data, t.maxp);
        let upem = head.u16(18)?;
        // the range the format allows
        if !(16..=16384).contains(&upem) {
            return None;
        }
        let post = table(data, t.post);
        Some(Info {
            units_per_em: upem,
            long_loca: head.i16(50)? == 1,
            mac_style: head.u16(44)?,
            num_glyphs: maxp.u16(4)?,
            num_h_metrics: hhea.u16(34)?,
            hhea_ascender: hhea.i16(4)?,
            hhea_descender: hhea.i16(6)?,
            hhea_line_gap: hhea.i16(8)?,
            os2: os2(table(data, t.os2)),
            underline_position: post.i16(8).unwrap_or(0),
            underline_thickness: post.i16(10).unwrap_or(0),
        })
    }

    /// The horizontal advance of glyph `gid` in font units, from `hmtx`; 0 when the table lacks it.
    pub fn advance(&self, hmtx: Bytes, gid: u16) -> u16 {
        let n = self.num_h_metrics;
        if n == 0 {
            return 0;
        }
        // glyphs past the last long metric share its advance
        let k = gid.min(n - 1) as usize;
        hmtx.u16(4 * k).unwrap_or(0)
    }

    pub fn italic(&self) -> bool {
        match self.os2 {
            Some(o) => o.fs_selection & (FS_ITALIC | FS_OBLIQUE) != 0,
            None => self.mac_style & MAC_ITALIC != 0,
        }
    }

    pub fn oblique(&self) -> bool {
        self.os2.is_some_and(|o| o.fs_selection & FS_OBLIQUE != 0)
    }

    /// The CSS weight, 1 to 1000.
    pub fn weight(&self) -> u16 {
        match self.os2 {
            Some(o) if (1..=1000).contains(&o.weight_class) => o.weight_class,
            Some(o) if o.fs_selection & FS_BOLD != 0 => 700,
            _ if self.mac_style & MAC_BOLD != 0 => 700,
            _ => 400,
        }
    }

    /// The width class, 1 (ultra-condensed) to 9 (ultra-expanded).
    pub fn width(&self) -> u16 {
        match self.os2 {
            Some(o) if (1..=9).contains(&o.width_class) => o.width_class,
            _ => 5,
        }
    }
}

fn os2(b: Bytes) -> Option<Os2> {
    let version = b.u16(0)?;
    let mut o = Os2 {
        version,
        weight_class: b.u16(4)?,
        width_class: b.u16(6)?,
        fs_selection: b.u16(62)?,
        typo_ascender: b.i16(68)?,
        typo_descender: b.i16(70)?,
        typo_line_gap: b.i16(72)?,
        win_ascent: b.u16(74)?,
        win_descent: b.u16(76)?,
        x_height: 0,
        cap_height: 0,
    };
    if version >= 2 {
        o.x_height = b.i16(86).unwrap_or(0);
        o.cap_height = b.i16(88).unwrap_or(0);
    }
    Some(o)
}
