//! Faces read from font files the caller gives: adding files and directories, metrics, coverage and
//! fallback.

use super::face::Face;
use super::select::MatchKey;
use super::sfnt::glyf::OutlineSink;
use crate::face::{FaceId, Metrics};
use crate::lru::{FxBuild, Lru};
use madcawl_unicode::Script;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

const MATCHES: usize = 512;
const FALLBACKS: usize = 1024;
const UNCOVERED: usize = 1024;
// directory levels below the one given that are searched for font files
const MAX_DIR_DEPTH: u8 = 4;

/// The faces of the font files added so far, the family mapping and fallback order, and the caches over
/// them. Nothing is read from the system's font configuration: without added files there are no faces, every
/// request gets [`FaceId`] 0 with zero metrics, and shaping gives no glyphs.
pub struct Fonts {
    pub(super) faces: Vec<Face>,
    by_name: HashMap<String, FaceId, FxBuild>,
    // generic or alias family (lowercase) to the family it stands for
    pub(super) generics: HashMap<String, String, FxBuild>,
    // families searched for a character the requested face lacks, in order
    fallback_order: Vec<String>,
    pub(super) matches: Lru<u64, (MatchKey, FaceId)>,
    fallbacks: Lru<(FaceId, Script), FaceId>,
    // characters no face has, so that each is not searched for through every face again
    uncovered: Lru<u32, ()>,
    uncovered_hits: u64,
    /// Characters of scripts that need complex shaping, shaped one glyph per character.
    pub(super) complex_chars: u64,
    /// Runs whose `GSUB` and `GPOS` work reached its limit, the lookups left unapplied.
    pub(super) layout_exhausted: u64,
    /// Lookups applied whose flag asks for mark attachment classes or a mark filtering set, not read here.
    pub(super) marks_unread: u64,
    /// Requests for bold or italic matched to a face of the family that is neither, without synthesizing.
    pub(super) nearest_styles: u64,
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

impl Fonts {
    pub fn new() -> Self {
        Fonts {
            faces: Vec::new(),
            by_name: HashMap::default(),
            generics: HashMap::default(),
            fallback_order: Vec::new(),
            matches: Lru::new(MATCHES, usize::MAX),
            fallbacks: Lru::new(FALLBACKS, usize::MAX),
            uncovered: Lru::new(UNCOVERED, usize::MAX),
            uncovered_hits: 0,
            complex_chars: 0,
            layout_exhausted: 0,
            marks_unread: 0,
            nearest_styles: 0,
        }
    }

    /// Adds the faces of a font file (a single font or a collection) held in memory; how many it had. Data
    /// that is not a font adds none.
    pub fn add_data(&mut self, data: Vec<u8>) -> usize {
        let data: Arc<[u8]> = data.into();
        let mut added = 0;
        for index in 0..super::sfnt::face_count(&data) {
            let Some(face) = Face::read(data.clone(), index) else {
                continue;
            };
            let id = FaceId(self.faces.len() as u32);
            if !face.names.postscript.is_empty() {
                self.by_name
                    .entry(face.names.postscript.clone())
                    .or_insert(id);
            }
            self.faces.push(face);
            added += 1;
        }
        self.forget_matches();
        added
    }

    /// Adds the faces of the font file at `path`.
    pub fn add_file(&mut self, path: &Path) -> std::io::Result<usize> {
        Ok(self.add_data(std::fs::read(path)?))
    }

    /// Adds the faces of every `.ttf`, `.otf`, `.ttc` and `.otc` file under `dir`, in the byte order of their
    /// paths so that face numbers do not depend on the order the file system lists them in. Files that cannot
    /// be read or are not fonts are passed over.
    pub fn add_dir(&mut self, dir: &Path) -> std::io::Result<usize> {
        let mut files = Vec::new();
        collect(dir, MAX_DIR_DEPTH, &mut files)?;
        files.sort();
        Ok(files.iter().map(|f| self.add_file(f).unwrap_or(0)).sum())
    }

    /// Maps a generic family (`serif`, `sans-serif`, `monospace`, `cursive`, `fantasy`, `system-ui`,
    /// `ui-monospace` …) or any other name to the family `family`.
    pub fn set_generic(&mut self, generic: &str, family: &str) {
        self.generics
            .insert(generic.to_ascii_lowercase(), family.to_owned());
        self.forget_matches();
    }

    /// The families searched, in this order, for a character the requested face lacks; after them every other
    /// face, in the order added.
    pub fn set_fallback(&mut self, families: &[&str]) {
        self.fallback_order = families.iter().map(|&f| f.to_owned()).collect();
        self.forget_matches();
    }

    /// How many faces have been added.
    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    /// Characters of scripts that need complex shaping (Arabic, Indic and others), which are shaped here one
    /// glyph per character without contextual forms or mark positioning.
    pub fn complex_chars(&self) -> u64 {
        self.complex_chars
    }

    /// Runs whose ligature and kerning work reached its limit (64 units a glyph, at least 16384, as in
    /// HarfBuzz), so that the lookups left were not applied: a malformed or hostile font.
    pub fn layout_exhausted(&self) -> u64 {
        self.layout_exhausted
    }

    /// Lookups applied whose flag asks for mark attachment classes or a mark filtering set; these are not
    /// read, so such a lookup passes over only the marks its ignore flags name.
    pub fn marks_unread(&self) -> u64 {
        self.marks_unread
    }

    /// Requests for bold (600 or more) or italic answered with a face of the family that is not, because the
    /// family has none: the nearest face is used as it is, with no bold or slant synthesized.
    pub fn nearest_styles(&self) -> u64 {
        self.nearest_styles
    }

    fn forget_matches(&mut self) {
        self.matches = Lru::new(MATCHES, usize::MAX);
        self.fallbacks = Lru::new(FALLBACKS, usize::MAX);
        self.uncovered = Lru::new(UNCOVERED, usize::MAX);
    }

    pub(crate) fn face(&self, id: FaceId) -> Option<&Face> {
        self.faces.get(id.0 as usize)
    }

    /// The face with PostScript name `name`.
    pub fn named(&mut self, name: &str) -> Option<FaceId> {
        self.by_name.get(name).copied()
    }

    pub fn metrics(&self, face: FaceId) -> Metrics {
        self.face(face).map_or(Metrics::default(), |f| f.metrics)
    }

    pub fn postscript_name(&self, face: FaceId) -> &str {
        self.face(face).map_or("", |f| &f.names.postscript)
    }

    pub fn family_name(&self, face: FaceId) -> &str {
        self.face(face).map_or("", |f| f.family())
    }

    /// The glyphs of `text` from `face`'s character map alone, one per UTF-16 code unit (no shaping and no
    /// fallback: a character the face lacks gets glyph 0, and the second unit of a surrogate pair glyph 0 with
    /// no advance), and their advances at `size` pixels; the total advance.
    pub fn nominal_glyphs(
        &mut self,
        face: FaceId,
        size: f32,
        text: &[u16],
        glyphs: &mut Vec<u16>,
        advances: &mut Vec<f64>,
    ) -> f64 {
        glyphs.clear();
        glyphs.resize(text.len(), 0);
        advances.clear();
        advances.resize(text.len(), 0.0);
        let Some(f) = self.face(face) else {
            return 0.0;
        };
        let mut total = 0.0;
        for (i, cp) in units(text) {
            let g = f.glyph(cp.unwrap_or(0xFFFD));
            glyphs[i] = g;
            advances[i] = f.scaled(f.advance(g) as i32, size);
            total += advances[i];
        }
        total
    }

    /// The ascent and descent of `face` at `size` pixels, from the metrics' 1/65536 em values.
    pub fn sized_extent(&mut self, face: FaceId, size: f32) -> (f64, f64) {
        self.face(face).map_or((0.0, 0.0), |f| f.sized_extent(size))
    }

    /// Sends the outline of glyph `glyph` of `face` to `sink`, in font units (divide by the face's
    /// `units_per_em` for ems), quadratic from `glyf` or cubic from `CFF` and `CFF2`; false when the face has
    /// no such glyph or its data is malformed.
    pub fn outline(&self, face: FaceId, glyph: u16, sink: &mut dyn OutlineSink) -> bool {
        self.face(face).is_some_and(|f| f.outline(glyph, sink))
    }

    /// Forgets the fallback faces found so far and the characters no face covers: a cached fallback is
    /// reused for any text of its script it covers, so forgetting them makes a document's faces
    /// independent of the documents before it.
    pub fn forget_fallbacks(&mut self) {
        self.fallbacks = Lru::new(FALLBACKS, usize::MAX);
        self.uncovered = Lru::new(UNCOVERED, usize::MAX);
    }

    /// Entries in the fallback cache, and how many it has evicted.
    pub fn fallback_stats(&self) -> (usize, u64) {
        (self.fallbacks.len(), self.fallbacks.evictions)
    }

    /// Characters held as covered by no face, and how many fallback searches they have spared.
    pub fn uncovered_stats(&self) -> (usize, u64) {
        (self.uncovered.len(), self.uncovered_hits)
    }

    /// Whether `face` has a glyph for every character of `text`; `glyphs` gets them, one per code unit.
    pub(crate) fn covers(&self, face: FaceId, text: &[u16], glyphs: &mut Vec<u16>) -> bool {
        glyphs.clear();
        glyphs.resize(text.len(), 0);
        let Some(f) = self.face(face) else {
            // without faces there is nothing to fall back to: the requested face stands for every character
            return self.faces.is_empty();
        };
        let mut all = true;
        for (i, cp) in units(text) {
            glyphs[i] = cp.map_or(0, |c| f.glyph(c));
            all &= glyphs[i] != 0;
        }
        all
    }

    /// A face for `text` (one grapheme cluster) when `base` lacks it: the cached fallback of `base` for the
    /// script if that covers it, otherwise the first that does among the fallback families (each at the face
    /// closest to `base`'s weight and style) and then every face in the order added; `base` when none does,
    /// which for a cluster of one character is remembered until faces or families change.
    pub(crate) fn fallback(
        &mut self,
        base: FaceId,
        script: Script,
        text: &[u16],
        glyphs: &mut Vec<u16>,
    ) -> FaceId {
        if let Some(&f) = self.fallbacks.get(&(base, script))
            && self.covers(f, text, glyphs)
        {
            return f;
        }
        let mut cps = units(text);
        let single = match (cps.next(), cps.next()) {
            (Some((_, Some(cp))), None) => Some(cp),
            _ => None,
        };
        if let Some(cp) = single
            && self.uncovered.get(&cp).is_some()
        {
            self.uncovered_hits += 1;
            return base;
        }
        let (weight, italic) = self.face(base).map_or((400.0, false), |f| {
            (f.info.weight() as f32, f.info.italic())
        });
        let order = std::mem::take(&mut self.fallback_order);
        let listed = order
            .iter()
            .filter_map(|fam| self.match_family(fam, weight, italic))
            .find(|&f| f != base && self.covers(f, text, glyphs));
        self.fallback_order = order;
        let found = listed.or_else(|| {
            (0..self.faces.len() as u32)
                .map(FaceId)
                .find(|&f| f != base && self.covers(f, text, glyphs))
        });
        match found {
            Some(f) => {
                self.fallbacks.insert((base, script), f, 1);
                f
            }
            None => {
                if let Some(cp) = single {
                    self.uncovered.insert(cp, (), 1);
                }
                base
            }
        }
    }
}

/// The code points of UTF-16 text with the offset of each one's first unit; `None` for a lone surrogate.
pub(super) fn units(text: &[u16]) -> impl Iterator<Item = (usize, Option<u32>)> + '_ {
    let mut i = 0;
    std::iter::from_fn(move || {
        let at = i;
        let u = *text.get(i)?;
        i += 1;
        let cp = match u {
            0xD800..=0xDBFF => match text.get(i) {
                Some(&l @ 0xDC00..=0xDFFF) => {
                    i += 1;
                    Some(0x10000 + ((u as u32 - 0xD800) << 10) + (l as u32 - 0xDC00))
                }
                _ => None,
            },
            0xDC00..=0xDFFF => None,
            _ => Some(u as u32),
        };
        Some((at, cp))
    })
}

fn collect(dir: &Path, depth: u8, out: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if depth > 0 {
                // a subdirectory that cannot be listed is passed over like an unreadable file
                let _ = collect(&path, depth - 1, out);
            }
            continue;
        }
        let font = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            ["ttf", "otf", "ttc", "otc"]
                .iter()
                .any(|x| e.eq_ignore_ascii_case(x))
        });
        if font {
            out.push(path);
        }
    }
    Ok(())
}
