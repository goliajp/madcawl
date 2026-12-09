//! Matching a family list, weight and style to an added face, by the font matching algorithm of CSS Fonts 4
//! (section 5.2): within the family, the closest width to normal, then style, then weight.

use super::face::Face;
use super::fonts::Fonts;
use crate::face::FaceId;
use crate::lru::FxBuild;
use std::hash::{BuildHasher, Hash, Hasher};

// a request to `select`, stored next to the face it matched
pub(crate) struct MatchKey {
    families: Box<[Box<str>]>,
    weight: u32,
    italic: bool,
}

const NORMAL_WIDTH: u16 = 5;
// the weight from which a browser would synthesize bold for a lighter face
const BOLD: f32 = 600.0;

// how far a face is from a request: smaller is closer, compared in order
fn distance(face: &Face, weight: f32, italic: bool) -> (u16, u8, u8, f32) {
    let width = face.info.width();
    let width = if width <= NORMAL_WIDTH {
        NORMAL_WIDTH - width
    } else {
        // wider faces only after every narrower one
        16 + width
    };
    let style = match (italic, face.info.oblique(), face.info.italic()) {
        (true, false, true) | (false, false, false) => 0,
        (_, true, _) => 1,
        _ => 2,
    };
    let have = face.info.weight() as f32;
    let (tier, gap) = weight_rank(weight, have);
    (width, style, tier, gap)
}

// CSS Fonts 4 weight matching: which group of weights `have` falls in for `want`, and how far into it
fn weight_rank(want: f32, have: f32) -> (u8, f32) {
    if (400.0..=500.0).contains(&want) {
        if have >= want && have <= 500.0 {
            (0, have - want)
        } else if have < want {
            (1, want - have)
        } else {
            (2, have - want)
        }
    } else if want < 400.0 {
        if have <= want {
            (0, want - have)
        } else {
            (1, have - want)
        }
    } else if have >= want {
        (0, have - want)
    } else {
        (1, want - have)
    }
}

impl Fonts {
    /// The system UI font: the family mapped to `system-ui`, else to `sans-serif`, else the first face added.
    pub fn system(&mut self) -> FaceId {
        ["system-ui", "sans-serif"]
            .iter()
            .find_map(|g| {
                let family = self.generics.get(*g)?.clone();
                self.match_family(&family, 400.0, false)
            })
            .unwrap_or(FaceId(0))
    }

    /// The first family of `families` that has faces, at the closest weight (CSS 1 to 1000) and style; the
    /// system font when none has. A face lighter than 600 for a weight of 600 or more, or an upright one for
    /// italic, is used as it is and counted in [`Fonts::nearest_styles`]. Generic and alias names go through the mapping set by
    /// [`Fonts::set_generic`]; `system-ui` and `ui-monospace` fall back to `sans-serif` and `monospace`.
    pub fn select(&mut self, families: &[&str], weight: f32, italic: bool) -> FaceId {
        let mut h = FxBuild::default().build_hasher();
        families.hash(&mut h);
        weight.to_bits().hash(&mut h);
        italic.hash(&mut h);
        let hash = h.finish();
        // the hash alone does not identify the request: family lists come from pages, so compare the key
        if let Some((key, id)) = self.matches.get(&hash)
            && key.weight == weight.to_bits()
            && key.italic == italic
            && key.families.len() == families.len()
            && key.families.iter().zip(families).all(|(a, b)| **a == **b)
        {
            let id = *id;
            self.count_nearest(id, weight, italic);
            return id;
        }
        let id = families
            .iter()
            .find_map(|f| self.resolve(f, weight, italic))
            .unwrap_or_else(|| self.system());
        let key = MatchKey {
            families: families.iter().map(|&f| f.into()).collect(),
            weight: weight.to_bits(),
            italic,
        };
        self.matches.insert(hash, (key, id), 1);
        self.count_nearest(id, weight, italic);
        id
    }

    // a bold or italic request answered by a face that is neither is drawn as that face, and counted
    fn count_nearest(&mut self, id: FaceId, weight: f32, italic: bool) {
        let Some(f) = self.face(id) else { return };
        let no_bold = weight >= BOLD && (f.info.weight() as f32) < BOLD;
        let no_italic = italic && !f.info.italic() && !f.info.oblique();
        self.nearest_styles += u64::from(no_bold || no_italic);
    }

    // a family name from a page: mapped through the generic table, or taken as a family
    fn resolve(&mut self, family: &str, weight: f32, italic: bool) -> Option<FaceId> {
        let lower = family.to_ascii_lowercase();
        let alias = match lower.as_str() {
            "system-ui" => Some("sans-serif"),
            "ui-monospace" => Some("monospace"),
            "ui-serif" => Some("serif"),
            "ui-sans-serif" => Some("sans-serif"),
            _ => None,
        };
        let mapped = self
            .generics
            .get(&lower)
            .or_else(|| alias.and_then(|a| self.generics.get(a)))
            .cloned();
        match mapped {
            Some(m) => self.match_family(&m, weight, italic),
            None if alias.is_some() || is_generic(&lower) => None,
            None => self.match_family(family, weight, italic),
        }
    }

    /// Whether any face added is of `family`.
    pub fn has_family(&self, family: &str) -> bool {
        self.faces.iter().any(|f| f.in_family(family))
    }

    /// The face of `family` closest to `weight` and `italic`; the first added among equally close ones.
    pub(crate) fn match_family(&self, family: &str, weight: f32, italic: bool) -> Option<FaceId> {
        let mut best: Option<(FaceId, (u16, u8, u8, f32))> = None;
        for (k, f) in self.faces.iter().enumerate() {
            if !f.in_family(family) {
                continue;
            }
            let d = distance(f, weight, italic);
            if best.is_none_or(|(_, b)| d < b) {
                best = Some((FaceId(k as u32), d));
            }
        }
        best.map(|(id, _)| id)
    }
}

fn is_generic(lower: &str) -> bool {
    matches!(
        lower,
        "serif"
            | "sans-serif"
            | "monospace"
            | "cursive"
            | "fantasy"
            | "math"
            | "emoji"
            | "fangsong"
    )
}
