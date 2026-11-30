//! A checked display list to the instances the GPU draws, in paint
//! order, moved by the view's scroll and cut to it: an entry wholly
//! outside the view or its clip makes no instance. Instances that use
//! an atlas page are batched by page; the rest join any batch. This part
//! is plain Rust, so it is tested and fuzzed without a GPU.
//!
//! A frame's work is bounded whatever the list holds: the instances, the
//! pixels they cover together and the dash and dot segments borders make
//! each have a cap, and at the first one reached the frame stops and says
//! it was cut. Reading a list that did not pass the check only draws
//! less, never panics.

use madcawl_wire::dlist::{self, Entries, HEADER_LEN, Header, MAX_CLIPS, Rect, kind};
use madcawl_wire::dlist_check::{AtlasShape, ListError, check};

use crate::border;

/// The most instances one frame draws: 6 MiB of instance buffer. A
/// screen of text at twice the pixels is about fifteen thousand glyphs.
pub const MAX_INSTANCES: usize = 1 << 16;
/// The most pixels one frame's instances cover together, in areas of
/// the view: what bounds the GPU's time on a frame (see `gpu::Limits`).
pub const MAX_COVER: f32 = 8.0;
/// The most dash and dot segments borders make in one frame; segments
/// outside the view are not made at all.
pub const MAX_DASHES: u64 = 1 << 15;

/// What a fragment works out coverage for.
pub mod shape {
    pub const RECT: u32 = 0;
    pub const QUAD: u32 = 1;
    pub const GLYPH: u32 = 2;
    pub const DOT: u32 = 3;
}

/// One shape, as the shader reads it: `a` and `b` by shape (a rect's
/// corners; a quad's four points, clockwise; a glyph's box and its
/// texel on the page; a dot's center and radius), the premultiplied
/// color, the clip box and the box of whole pixels covered.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Instance {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub color: [f32; 4],
    pub clip: [f32; 4],
    pub bbox: [f32; 4],
    pub kind: [u32; 4],
}

/// The part of the page shown: device pixels scrolled to and the size
/// of the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    pub scroll_x: i32,
    pub scroll_y: i32,
    pub width: u32,
    pub height: u32,
}

/// A run of instances drawn with one atlas page bound, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Batch {
    pub page: Option<u16>,
    pub start: u32,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Built {
    pub instances: usize,
    /// A cap was reached and the rest of the list left out
    pub cut: bool,
    /// The pixels covered, in areas of the view
    pub cover: f32,
    /// Entries, glyphs and dash segments looked at: the frame's CPU work
    pub steps: u64,
}

pub struct Builder {
    pub instances: Vec<Instance>,
    pub batches: Vec<Batch>,
    clips: Vec<[f32; 4]>,
    max: usize,
    max_cover: f32,
    pub(crate) cut: bool,
    pub(crate) view: [f32; 4],
    cover_left: f64,
    pub(crate) dashes_left: u64,
    pub(crate) steps: u64,
}

impl Default for Builder {
    fn default() -> Builder {
        Builder::new(MAX_INSTANCES)
    }
}

/// An sRGB color, not premultiplied, as the shader blends it.
pub fn premul(c: [u8; 4]) -> [f32; 4] {
    let a = c[3] as f32 / 255.0;
    [c[0] as f32 / 255.0 * a, c[1] as f32 / 255.0 * a, c[2] as f32 / 255.0 * a, a]
}

pub(crate) fn meet(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

impl Builder {
    pub fn new(max_instances: usize) -> Builder {
        Builder {
            instances: Vec::new(),
            batches: Vec::new(),
            clips: Vec::new(),
            max: max_instances,
            max_cover: MAX_COVER,
            cut: false,
            view: [0.0; 4],
            cover_left: 0.0,
            dashes_left: 0,
            steps: 0,
        }
    }

    pub fn set_max(&mut self, max_instances: usize) {
        self.max = max_instances;
    }

    pub fn set_max_cover(&mut self, views: f32) {
        self.max_cover = views;
    }

    /// Checks `list` against `atlas` and builds its instances for `view`.
    pub fn build(&mut self, list: &[u8], atlas: AtlasShape, view: View) -> Result<(Header, Built), ListError> {
        let header = check(list, atlas)?;
        Ok((header, self.instances_of(list, &header, view)))
    }

    /// The instances of `list`, whose header is `header`, for `view`. The
    /// list is one that passed the check; one that did not draws less.
    pub fn instances_of(&mut self, list: &[u8], header: &Header, view: View) -> Built {
        self.instances.clear();
        self.batches.clear();
        self.clips.clear();
        self.cut = false;
        self.steps = 0;
        self.dashes_left = MAX_DASHES;
        self.view = [0.0, 0.0, view.width as f32, view.height as f32];
        let area = f64::from(view.width) * f64::from(view.height);
        self.cover_left = area * f64::from(self.max_cover);
        self.clips.push(self.view);
        let (ox, oy) = (view.scroll_x as f32, view.scroll_y as f32);
        let moved = |r: Rect| [r.x - ox, r.y - oy, r.right() - ox, r.bottom() - oy];
        let body = list.get(HEADER_LEN..HEADER_LEN.saturating_add(header.body as usize)).unwrap_or(&[]);
        for e in Entries::new(body) {
            if self.cut {
                break;
            }
            self.steps += 1;
            let Ok((_, raw)) = e else { break };
            let Some(need) = dlist::body_len(raw.kind) else { continue };
            let Some(&clip) = self.clips.get(raw.clip as usize) else { continue };
            if raw.body.len() < need {
                continue;
            }
            match raw.kind {
                kind::CLIP if self.clips.len() <= MAX_CLIPS as usize => self.clips.push(meet(moved(raw.rect()), clip)),
                kind::CLIP => {}
                kind::RECT => {
                    let a = moved(raw.rect());
                    self.push(Instance { a, color: premul(raw.color()), clip, kind: [shape::RECT, 0, 0, 0], ..Default::default() }, a, None);
                }
                kind::BORDER => border::push(self, &raw.border(), (ox, oy), clip),
                _ => self.glyphs(&raw, (view.scroll_x, view.scroll_y), clip),
            }
        }
        let cover = (area * f64::from(self.max_cover) - self.cover_left) / area.max(1.0);
        let built = Built { instances: self.instances.len(), cut: self.cut, cover: cover as f32, steps: self.steps };
        self.trim_to_use();
        built
    }

    fn glyphs(&mut self, raw: &dlist::Raw, (sx, sy): (i32, i32), clip: [f32; 4]) {
        let (color, n, g) = raw.run();
        let color = premul(color);
        for i in 0..n as usize {
            let Some(gl) = dlist::glyph_at(g, i) else { break };
            if self.cut {
                return;
            }
            self.steps += 1;
            // whole pixels: a glyph's bitmap lands exactly on the target's
            let (x, y) = ((i64::from(gl.x) - i64::from(sx)) as f32, (i64::from(gl.y) - i64::from(sy)) as f32);
            let a = [x, y, x + f32::from(gl.w), y + f32::from(gl.h)];
            let b = [f32::from(gl.ax), f32::from(gl.ay), 0.0, 0.0];
            self.push(Instance { a, b, color, clip, kind: [shape::GLYPH, 0, 0, 0], ..Default::default() }, a, Some(gl.page));
        }
    }

    /// Adds `inst`, whose shape lies in `bounds`, unless it covers no
    /// pixel of the view and its clip; at a cap, sets `cut` instead.
    pub(crate) fn push(&mut self, mut inst: Instance, bounds: [f32; 4], page: Option<u16>) {
        let c = meet(inst.clip, self.view);
        let b = [bounds[0].floor().max(c[0].floor()), bounds[1].floor().max(c[1].floor()), bounds[2].ceil().min(c[2].ceil()), bounds[3].ceil().min(c[3].ceil())];
        // written so that a NaN anywhere covers nothing
        if !(b[0] < b[2] && b[1] < b[3] && inst.color[3] > 0.0) {
            return;
        }
        let area = f64::from(b[2] - b[0]) * f64::from(b[3] - b[1]);
        if self.instances.len() >= self.max || area > self.cover_left {
            self.cut = true;
            return;
        }
        self.cover_left -= area;
        inst.bbox = b;
        let at = self.instances.len() as u32;
        self.instances.push(inst);
        match self.batches.last_mut() {
            Some(last) if page.is_none() || last.page.is_none() || last.page == page => {
                last.page = last.page.or(page);
                last.count += 1;
            }
            _ => self.batches.push(Batch { page, start: at, count: 1 }),
        }
    }

    /// Gives back room a much larger frame before left: the vectors keep
    /// at most four times what this frame used.
    fn trim_to_use(&mut self) {
        let keep = |used: usize, cap: usize| cap > 4 * used.max(256);
        if keep(self.instances.len(), self.instances.capacity()) {
            self.instances.shrink_to(2 * self.instances.len());
        }
        if keep(self.batches.len(), self.batches.capacity()) {
            self.batches.shrink_to(2 * self.batches.len());
        }
        if keep(self.clips.len(), self.clips.capacity()) {
            self.clips.shrink_to(2 * self.clips.len());
        }
    }

    /// Gives back all the room, for a pane not shown.
    pub fn release(&mut self) {
        self.instances = Vec::new();
        self.batches = Vec::new();
        self.clips = Vec::new();
    }
}

#[cfg(test)]
#[path = "instances_tests.rs"]
mod tests;
