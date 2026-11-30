//! The checks a display list passes before a compositor uses any entry
//! of it: the list comes from an untrusted process. Kinds this build
//! knows have their bodies checked field by field: rectangles finite and
//! within the page (with [`SLACK`] around it), widths finite and not
//! negative, line styles known, clips defined before they are used,
//! glyphs on pages the pane's atlas has and inside them. The counts the
//! header states are the counts there are, and every count is under its
//! cap. A list that passes can be drawn without another check, as long
//! as the bytes are not changed after it passed: a compositor checks a
//! copy of its own.

use crate::dlist::{self, Entries, HEADER_LEN, Header, MAX_BYTES, MAX_CLIPS, MAX_ENTRIES, MAX_EXTENT, MAX_GLYPHS, RANGE, Raw, Rect, SLACK, kind, line};
use crate::version::Outcome;

/// What the atlas a list names has, for its glyphs to be checked
/// against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtlasShape {
    pub pages: u32,
    pub side: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListError {
    Short,
    Magic,
    Version(Outcome),
    Length,
    /// The body the header states reaches past the buffer, or the buffer
    /// is past the largest
    Body,
    /// The page size, the scale or a count in the header is out of range
    Header,
    /// An entry at this offset of the body is bad
    Entry(usize, Why),
    /// The entries or glyphs counted are not what the header states
    Counts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The head or body reaches past the list
    Cut,
    /// The body is shorter than the kind needs
    Short,
    /// The clip is not one defined before it
    Clip,
    Rect,
    Width,
    Line,
    /// A glyph run's count does not fit its body
    Count,
    /// A glyph names a page the atlas does not have, or lies outside it
    Page,
    /// A glyph's bitmap is placed outside the page
    Place,
    TooMany,
}

impl std::fmt::Display for ListError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a bad display list: {self:?}")
    }
}

impl std::error::Error for ListError {}

/// Checks the list at the start of `b` against `atlas`, the shape of
/// the pane's atlas the list names (`dlist::atlas_of`).
pub fn check(b: &[u8], atlas: AtlasShape) -> Result<Header, ListError> {
    if b.len() < HEADER_LEN {
        return Err(ListError::Short);
    }
    if b[0..4] != dlist::MAGIC {
        return Err(ListError::Magic);
    }
    let (theirs, mut h) = Header::raw(b);
    if theirs.min > theirs.cur {
        return Err(ListError::Version(Outcome::PeerTooNew(theirs)));
    }
    h.version = match RANGE.negotiate(theirs) {
        Outcome::Agreed(v) => v,
        o => return Err(ListError::Version(o)),
    };
    if dlist::u32_at(b, 8) as usize != HEADER_LEN {
        return Err(ListError::Length);
    }
    if b.len() as u64 > MAX_BYTES || h.body as usize > b.len() - HEADER_LEN {
        return Err(ListError::Body);
    }
    let sizes = [h.width, h.height].iter().all(|v| (1..=MAX_EXTENT).contains(v));
    let atlas_ok = h.atlas < crate::atlas::PER_PANE;
    if !sizes || !atlas_ok || !crate::host::SCALE_RANGE.contains(&h.scale) || h.entries > MAX_ENTRIES || h.glyphs > MAX_GLYPHS {
        return Err(ListError::Header);
    }
    let mut c = Checker { h: &h, atlas, clips: 0, entries: 0, glyphs: 0 };
    for e in Entries::new(&b[HEADER_LEN..HEADER_LEN + h.body as usize]) {
        let (at, raw) = e.map_err(|at| ListError::Entry(at, Why::Cut))?;
        c.entry(&raw).map_err(|why| ListError::Entry(at, why))?;
    }
    match (c.entries, c.glyphs) == (h.entries, h.glyphs) {
        true => Ok(h),
        false => Err(ListError::Counts),
    }
}

struct Checker<'h> {
    h: &'h Header,
    atlas: AtlasShape,
    clips: u32,
    entries: u32,
    glyphs: u32,
}

impl Checker<'_> {
    fn entry(&mut self, e: &Raw) -> Result<(), Why> {
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Err(Why::TooMany);
        }
        let Some(need) = dlist::body_len(e.kind) else { return Ok(()) };
        if e.body.len() < need {
            return Err(Why::Short);
        }
        if u32::from(e.clip) > self.clips {
            return Err(Why::Clip);
        }
        match e.kind {
            kind::CLIP => {
                self.rect(e.rect())?;
                self.clips += 1;
                match self.clips <= MAX_CLIPS {
                    true => Ok(()),
                    false => Err(Why::TooMany),
                }
            }
            kind::RECT => self.rect(e.rect()),
            kind::BORDER => {
                let b = e.border();
                self.rect(b.rect)?;
                let max = self.h.width.max(self.h.height) as f32;
                if !b.widths.iter().all(|w| w.is_finite() && (0.0..=max).contains(w)) {
                    return Err(Why::Width);
                }
                match b.lines.iter().all(|l| *l < line::COUNT) {
                    true => Ok(()),
                    false => Err(Why::Line),
                }
            }
            _ => self.run(e),
        }
    }

    fn rect(&self, r: Rect) -> Result<(), Why> {
        let ok = [r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite())
            && r.w >= 0.0
            && r.h >= 0.0
            && r.x >= -SLACK
            && r.y >= -SLACK
            && r.right() <= self.h.width as f32 + SLACK
            && r.bottom() <= self.h.height as f32 + SLACK;
        match ok {
            true => Ok(()),
            false => Err(Why::Rect),
        }
    }

    fn run(&mut self, e: &Raw) -> Result<(), Why> {
        let (_, n, g) = e.run();
        if (n as usize).checked_mul(dlist::GLYPH_LEN).is_none_or(|need| need > g.len()) {
            return Err(Why::Count);
        }
        self.glyphs = self.glyphs.saturating_add(n);
        if self.glyphs > MAX_GLYPHS {
            return Err(Why::TooMany);
        }
        let (slack, w, h) = (SLACK as i64, i64::from(self.h.width), i64::from(self.h.height));
        for i in 0..n as usize {
            let gl = dlist::glyph_at(g, i).ok_or(Why::Count)?;
            let on_page = |at: u16, len: u16| len > 0 && u32::from(at) + u32::from(len) <= self.atlas.side;
            if u32::from(gl.page) >= self.atlas.pages || !on_page(gl.ax, gl.w) || !on_page(gl.ay, gl.h) {
                return Err(Why::Page);
            }
            let inside = |at: i32, len: u16, max: i64| i64::from(at) >= -slack && i64::from(at) + i64::from(len) <= max + slack;
            if !inside(gl.x, gl.w, w) || !inside(gl.y, gl.h, h) {
                return Err(Why::Place);
            }
        }
        Ok(())
    }
}
