//! Simple shaping of one run in one face: the character map, `hmtx` advances, standard ligatures from `GSUB`,
//! and pair kerning from `GPOS` or the legacy `kern` table. Scripts that need contextual forms or mark
//! positioning get one glyph per character, and are counted.

use super::fonts::{Fonts, units};
use super::otl::{self, Gdef, Slot, Work, gpos, gsub, kern};
use crate::shape::{Glyph, NO_LIGATURES, RunSpec};
use crate::shaper::script_of;
use madcawl_unicode::{Script, mirror, props};

#[derive(Default)]
pub(crate) struct Scratch {
    slots: Vec<Slot>,
    lookups: Vec<u16>,
}

/// Appends the glyphs of `text` shaped as `spec` says to `out` and returns their total advance.
pub(crate) fn shape(
    fonts: &mut Fonts,
    spec: &RunSpec,
    text: &[u16],
    scratch: &mut Scratch,
    out: &mut Vec<Glyph>,
) -> f32 {
    let script = script_of(text);
    let Some(face) = fonts.faces.get(spec.face.0 as usize) else {
        return 0.0;
    };
    let slots = &mut scratch.slots;
    slots.clear();
    let mut complex = 0;
    for (i, cp) in units(text) {
        let cp = cp.unwrap_or(0xFFFD);
        complex += u64::from(!simple(props(cp).script));
        // right to left, a mirrored character takes its mirror's glyph
        let cp = if spec.rtl {
            mirror(cp).unwrap_or(cp)
        } else {
            cp
        };
        slots.push(Slot {
            glyph: face.glyph(cp),
            cluster: spec.base + i as u32,
            ..Slot::default()
        });
    }
    let tag = tag(script);
    let mut work = Work::new(slots.len());
    let gdef = Gdef(face.table(face.tables.gdef));
    let gsub_table = face.table(face.tables.gsub);
    if spec.features & NO_LIGATURES == 0 {
        otl::feature_lookups(gsub_table, tag, *b"liga", &mut scratch.lookups);
        gsub::ligatures(gsub_table, gdef, &scratch.lookups, slots, &mut work);
    }
    for s in slots.iter_mut() {
        s.advance = face.advance(s.glyph) as i32;
    }
    let gpos_table = face.table(face.tables.gpos);
    otl::feature_lookups(gpos_table, tag, *b"kern", &mut scratch.lookups);
    if scratch.lookups.is_empty() {
        kern::pairs(face.table(face.tables.kern), slots);
    } else {
        gpos::pairs(gpos_table, gdef, &scratch.lookups, slots, &mut work);
    }
    if spec.rtl {
        slots.reverse();
    }
    let mut total = 0.0f64;
    for s in slots.iter() {
        let advance = face.scaled(s.advance, spec.size);
        out.push(Glyph {
            id: s.glyph,
            face: spec.face,
            advance: advance as f32,
            dx: face.scaled(s.dx, spec.size) as f32,
            dy: face.scaled(s.dy, spec.size) as f32,
            cluster: s.cluster,
        });
        total += advance;
    }
    fonts.complex_chars += complex;
    fonts.layout_exhausted += u64::from(work.exhausted);
    fonts.marks_unread += u64::from(work.marks_unread);
    total as f32
}

// scripts shaped right by the character map, ligatures and pair kerning alone
fn simple(s: Script) -> bool {
    use Script::*;
    matches!(
        s,
        Common
            | Inherited
            | Unknown
            | Latin
            | Greek
            | Cyrillic
            | Armenian
            | Georgian
            | Han
            | Hiragana
            | Katakana
            | Hangul
            | Bopomofo
    )
}

// the OpenType script tag `GSUB` and `GPOS` features are looked up under
fn tag(s: Script) -> [u8; 4] {
    match s {
        Script::Latin => *b"latn",
        Script::Greek => *b"grek",
        Script::Cyrillic => *b"cyrl",
        Script::Armenian => *b"armn",
        Script::Georgian => *b"geor",
        Script::Han => *b"hani",
        Script::Hiragana | Script::Katakana => *b"kana",
        Script::Hangul => *b"hang",
        Script::Bopomofo => *b"bopo",
        _ => *b"DFLT",
    }
}
