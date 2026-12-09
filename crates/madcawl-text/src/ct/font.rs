//! Font faces through CoreText: matching a family list, weight and style to an installed face, metrics, sized
//! instances, and per-script fallback.

use super::ffi::{self, Cf};
use crate::face::{FaceId, Metrics};
use crate::lru::{FxBuild, Lru};
use madcawl_unicode::Script;
use std::collections::HashMap;
use std::sync::Arc;

struct Face {
    // the face at REF_SIZE; sized instances are copies of it
    font: Cf,
    postscript: String,
    family: String,
    metrics: Metrics,
}

// a request to `select`, stored next to the face it matched
pub(super) struct MatchKey {
    pub(super) families: Box<[Box<str>]>,
    pub(super) weight: u32,
    pub(super) italic: bool,
}

pub(super) const REF_SIZE: f64 = 16.0;
const INSTANCES: usize = 256;
const MATCHES: usize = 512;
const FALLBACKS: usize = 1024;

/// The faces met so far and the caches over them. Faces are never dropped: there is at most one entry per
/// installed (or registered) face, so the table is bounded by what the system has.
pub struct Fonts {
    faces: Vec<Face>,
    by_name: HashMap<String, FaceId, FxBuild>,
    instances: Lru<(FaceId, u32), Arc<Cf>>,
    pub(super) matches: Lru<u64, (MatchKey, FaceId)>,
    fallbacks: Lru<(FaceId, Script), FaceId>,
    system: Option<FaceId>,
}

fn metrics(font: &Cf) -> Metrics {
    let f = font.get();
    // SAFETY: `f` is a live CTFont
    unsafe {
        let size = ffi::CTFontGetSize(f);
        let em = |v: f64| (v / size) as f32;
        Metrics {
            ascent: em(ffi::CTFontGetAscent(f)),
            descent: em(ffi::CTFontGetDescent(f)),
            leading: em(ffi::CTFontGetLeading(f)),
            x_height: em(ffi::CTFontGetXHeight(f)),
            cap_height: em(ffi::CTFontGetCapHeight(f)),
            underline_position: em(ffi::CTFontGetUnderlinePosition(f)),
            underline_thickness: em(ffi::CTFontGetUnderlineThickness(f)),
            units_per_em: ffi::CTFontGetUnitsPerEm(f),
        }
    }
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
            instances: Lru::new(INSTANCES, usize::MAX),
            matches: Lru::new(MATCHES, usize::MAX),
            fallbacks: Lru::new(FALLBACKS, usize::MAX),
            system: None,
        }
    }

    /// Registers a CTFont (at any size) and returns its face, the existing one for a PostScript name met before.
    pub(crate) fn intern(&mut self, font: Cf) -> FaceId {
        // SAFETY: `font` is a live CTFont
        let name = ffi::Cf::new(unsafe { ffi::CTFontCopyPostScriptName(font.get()) })
            .map(|s| ffi::to_string(&s));
        let name = name.unwrap_or_default();
        // a face without a PostScript name is not looked up by it
        if !name.is_empty()
            && let Some(&id) = self.by_name.get(&name)
        {
            return id;
        }
        // SAFETY: as above; a null result leaves the family empty
        let family = ffi::Cf::new(unsafe { ffi::CTFontCopyFamilyName(font.get()) })
            .map(|s| ffi::to_string(&s));
        // SAFETY: copying a live font at another size
        let font = Cf::new(unsafe {
            ffi::CTFontCreateCopyWithAttributes(
                font.get(),
                REF_SIZE,
                std::ptr::null(),
                std::ptr::null(),
            )
        })
        .unwrap_or(font);
        let id = FaceId(self.faces.len() as u32);
        let metrics = metrics(&font);
        self.faces.push(Face {
            font,
            postscript: name.clone(),
            family: family.unwrap_or_default(),
            metrics,
        });
        if !name.is_empty() {
            self.by_name.insert(name, id);
        }
        id
    }

    /// The system UI font.
    pub fn system(&mut self) -> FaceId {
        if let Some(id) = self.system {
            return id;
        }
        // SAFETY: the null language selects the user's
        let font = Cf::new(unsafe {
            ffi::CTFontCreateUIFontForLanguage(ffi::kCTFontUIFontSystem, REF_SIZE, std::ptr::null())
        });
        let id = match font {
            Some(f) => self.intern(f),
            None => self.named("Helvetica").unwrap_or(FaceId(0)),
        };
        self.system = Some(id);
        id
    }

    /// The installed face with PostScript name `name`, or the one CoreText gives in its place.
    pub fn named(&mut self, name: &str) -> Option<FaceId> {
        let s = ffi::string(name)?;
        // SAFETY: `s` is a live CFString
        let f = Cf::new(unsafe { ffi::CTFontCreateWithName(s.get(), REF_SIZE, std::ptr::null()) })?;
        Some(self.intern(f))
    }

    pub fn metrics(&self, face: FaceId) -> Metrics {
        self.faces[face.0 as usize].metrics
    }

    pub fn postscript_name(&self, face: FaceId) -> &str {
        &self.faces[face.0 as usize].postscript
    }

    pub fn family_name(&self, face: FaceId) -> &str {
        &self.faces[face.0 as usize].family
    }

    /// The face as a CTFont at `size` pixels. CoreText takes a size of 0 or less for its default size, 12:
    /// what is measured or drawn at such a size is to be nothing, which every caller sees to (the advances,
    /// extents and drawing above, and shaping).
    pub(crate) fn instance(&mut self, face: FaceId, size: f32) -> Arc<Cf> {
        let key = (face, size.to_bits());
        if let Some(f) = self.instances.get(&key) {
            return f.clone();
        }
        let base = &self.faces[face.0 as usize].font;
        // SAFETY: copying a live font at another size
        let made = Cf::new(unsafe {
            ffi::CTFontCreateCopyWithAttributes(
                base.get(),
                size as f64,
                std::ptr::null(),
                std::ptr::null(),
            )
        });
        let f = Arc::new(match made {
            Some(m) => m,
            // SAFETY: retaining a live font; the new reference is owned by the result
            None => {
                Cf::new(unsafe { ffi::CFRetain(base.get()) }).expect("CFRetain of a live object")
            }
        });
        self.instances.insert(key, f.clone(), 1);
        f
    }

    /// Whether `face` has a glyph for every character of `text`.
    pub(crate) fn covers(&self, face: FaceId, text: &[u16], glyphs: &mut Vec<u16>) -> bool {
        glyphs.clear();
        glyphs.resize(text.len(), 0);
        let f = self.faces[face.0 as usize].font.get();
        // SAFETY: both buffers have text.len() units
        unsafe {
            ffi::CTFontGetGlyphsForCharacters(
                f,
                text.as_ptr(),
                glyphs.as_mut_ptr(),
                text.len() as ffi::CFIndex,
            )
        }
    }

    /// A face for `text` (one grapheme cluster) when `base` lacks it: the cached fallback of `base` for the
    /// script if that covers it, otherwise the one CoreText picks, which then replaces the cached one.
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
        let Some(s) = ffi::utf16(text) else {
            return base;
        };
        let range = ffi::CFRange {
            location: 0,
            length: text.len() as ffi::CFIndex,
        };
        let b = self.faces[base.0 as usize].font.get();
        // SAFETY: `b` and `s` are live; the range lies within `s`
        let Some(f) = Cf::new(unsafe { ffi::CTFontCreateForString(b, s.get(), range) }) else {
            return base;
        };
        let id = self.intern(f);
        self.fallbacks.insert((base, script), id, 1);
        id
    }

    /// Forgets the fallback faces found so far. A cached fallback is reused for any text of its script it
    /// covers, so which face a character gets depends on the text met before; forgetting them makes a
    /// document's faces independent of the documents before it.
    pub fn forget_fallbacks(&mut self) {
        self.fallbacks = Lru::new(FALLBACKS, usize::MAX);
    }

    /// Entries in the fallback cache, and how many it has evicted.
    pub fn fallback_stats(&self) -> (usize, u64) {
        (self.fallbacks.len(), self.fallbacks.evictions)
    }

    /// The glyphs of `text` from `face`'s character map alone, one per UTF-16 code unit (no shaping and no
    /// fallback: a unit the face lacks gets glyph 0), into `glyphs`, and their advances at `size` pixels into
    /// `advances`; the total advance.
    pub fn nominal_glyphs(
        &mut self,
        face: FaceId,
        size: f32,
        text: &[u16],
        glyphs: &mut Vec<u16>,
        advances: &mut Vec<f64>,
    ) -> f64 {
        let font = self.instance(face, size);
        glyphs.clear();
        glyphs.resize(text.len(), 0);
        let mut sizes = vec![ffi::CGSize::default(); text.len()];
        // SAFETY: both buffers hold one entry per UTF-16 unit; `font` is a live CTFont
        let width = unsafe {
            ffi::CTFontGetGlyphsForCharacters(
                font.get(),
                text.as_ptr(),
                glyphs.as_mut_ptr(),
                text.len() as ffi::CFIndex,
            );
            ffi::CTFontGetAdvancesForGlyphs(
                font.get(),
                0,
                glyphs.as_ptr(),
                sizes.as_mut_ptr(),
                glyphs.len() as ffi::CFIndex,
            )
        };
        advances.clear();
        // CoreText takes a size of 0 for its default size
        if size <= 0.0 {
            advances.resize(glyphs.len(), 0.0);
            return 0.0;
        }
        advances.extend(sizes.iter().map(|s| s.width));
        width
    }

    /// The ascent and descent of `face` at `size` pixels.
    pub fn sized_extent(&mut self, face: FaceId, size: f32) -> (f64, f64) {
        if size <= 0.0 {
            return (0.0, 0.0);
        }
        let font = self.instance(face, size);
        // SAFETY: `font` is a live CTFont
        unsafe {
            (
                ffi::CTFontGetAscent(font.get()),
                ffi::CTFontGetDescent(font.get()),
            )
        }
    }

    /// Calls `f` with the face at `size` pixels as a `CTFontRef`, which stays alive for the call, to draw
    /// glyphs a shaped word holds; `None`, not calling it, for a size of 0 or less, which CoreText would
    /// draw at its default size where text of font-size 0 draws nothing.
    pub fn with_ct_font<R>(
        &mut self,
        face: FaceId,
        size: f32,
        f: impl FnOnce(*const std::ffi::c_void) -> R,
    ) -> Option<R> {
        if size <= 0.0 {
            return None;
        }
        let font = self.instance(face, size);
        Some(f(font.get()))
    }
}
