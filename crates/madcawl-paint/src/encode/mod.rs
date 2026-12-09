//! A display list to its wire form in a list buffer, for a compositor to
//! draw: every entry in device pixels at one scale, clips written before
//! the first entry under them, and every glyph drawn into the pane's
//! atlas before the list points at it. Glyph pens are placed the way the
//! raster places them: across, a whole pixel and one of as many positions
//! in it as CoreGraphics uses for the glyph's size (four from 8.5 to 11.5
//! device px, fewer above, five below); down, a whole pixel; both rounded
//! down in the raster's y-up space. A
//! replaced element's placeholder becomes the four sides of the one-pixel
//! rectangle the raster strokes. Entries lying beyond the page
//! (with the wire's slack around it) are left out and counted.

mod atlas;
mod glyph;
mod place;

use std::collections::HashMap;

use madcawl_text::Fonts;
use madcawl_wire::dlist::{Border, Glyph, Header, MAX_EXTENT, Rect, SLACK};
use madcawl_wire::dlist_write::Writer;
use place::{Extent, baseline, frame, line, pen, phases};

pub use atlas::GlyphAtlas;

use crate::list::{DisplayList, Item, Rgba};

/// What encoding one list came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Encoded {
    pub header: Header,
    /// Entries or glyphs past the buffer's room or the caps
    pub dropped: u64,
    /// Entries or glyphs beyond the page
    pub culled: u64,
    /// Glyphs left out because the atlas was full
    pub missing: u64,
}

/// The page a list is written for.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    /// Device pixels per CSS px
    pub scale: f32,
    /// The document's size, CSS px
    pub size: (f32, f32),
    /// The commit the list is written for
    pub generation: u64,
    /// Which of the pane's atlases this encoder's atlas is
    pub atlas: u32,
}

/// What stays from one list to the next: one of the pane's atlases and
/// scratch space. A pane has an encoder for each atlas.
pub struct Encoder {
    pub atlas: GlyphAtlas,
    /// Each face's number in the atlas's keys, by PostScript name: face
    /// ids are only good within one layout's font table
    faces: HashMap<String, u32>,
    clips: Vec<Option<u16>>,
    chain: Vec<u32>,
}

// the raster's placeholder for a replaced element: a one-px stroke of 0.78 gray
const PLACEHOLDER: [u8; 4] = [199, 199, 199, 255];

impl Encoder {
    pub fn new(atlas: GlyphAtlas) -> Encoder {
        Encoder {
            atlas,
            faces: HashMap::new(),
            clips: Vec::new(),
            chain: Vec::new(),
        }
    }

    /// Empties the atlas: every glyph is drawn again when a list needs it.
    pub fn reset_atlas(&mut self) {
        self.atlas.reset();
        self.faces.clear();
    }

    fn face_key(&mut self, name: &str) -> u32 {
        let n = self.faces.len() as u32;
        *self.faces.entry(name.to_string()).or_insert(n)
    }

    /// Writes `list` into `out` for `at`, its glyphs into `atlas_mem`, the
    /// atlas region this encoder's atlas describes.
    pub fn encode(
        &mut self,
        list: &DisplayList,
        fonts: &mut Fonts,
        at: Page,
        atlas_mem: &mut [u8],
        out: &mut [u8],
    ) -> Encoded {
        let scale = at.scale;
        let extent = |v: f32| ((v * scale).ceil() as u32).clamp(1, MAX_EXTENT);
        let (width, height) = (extent(at.size.0), extent(at.size.1));
        let page = Extent {
            s: scale,
            w: width as f32,
            h: height as f32,
        };
        self.clips.clear();
        self.clips.resize(list.clips.len(), None);
        let mut w = Writer::new(out);
        let (mut culled, mut missing) = (0u64, 0u64);
        for e in &list.entries {
            let clip = self.clip(&mut w, list, &page, e.clip);
            match &e.item {
                Item::Rect { rect, color } | Item::Decoration { rect, color } => {
                    match page.cut(&page.rect(rect)) {
                        Some(r) => w.rect(clip, r, color.0),
                        None => culled += 1,
                    }
                }
                Item::Border {
                    rect,
                    widths,
                    colors,
                    lines,
                } => {
                    let b = Border {
                        rect: page.rect(rect),
                        widths: widths.map(|v| v * scale),
                        colors: colors.map(|c: Rgba| c.0),
                        lines: lines.map(line),
                    };
                    match page.inside(&b.rect) {
                        true => w.border(clip, &b),
                        false => culled += 1,
                    }
                }
                // the wire form has no image pixels yet: a loaded image is drawn as its placeholder too,
                // framing its content box (a picture's rect), where one that did not load is framed at
                // its border box; the two differ only for an image with padding or a border
                Item::Image { rect } | Item::Picture { rect, .. } => {
                    let r = page.rect(rect);
                    match page.inside(&r) {
                        true => frame(r, scale)
                            .into_iter()
                            .for_each(|side| w.rect(clip, side, PLACEHOLDER)),
                        false => culled += 1,
                    }
                }
                Item::Glyphs {
                    face,
                    size,
                    color,
                    glyphs,
                } => {
                    let g = &list.glyphs[glyphs.start as usize..glyphs.end as usize];
                    w.run(clip, color.0);
                    let face_key = self.face_key(fonts.postscript_name(*face));
                    let n = phases(*size * scale);
                    let (atlas, sizes) = (&mut self.atlas, (*size, scale));
                    fonts.with_ct_font(*face, *size, |font| {
                        for p in g {
                            let (ix, phase) = pen(p.x * scale, n);
                            let iy = baseline(p.y * scale);
                            let key = atlas::Key {
                                face: face_key,
                                size: sizes.0.to_bits(),
                                scale: sizes.1.to_bits(),
                                glyph: p.id,
                                phase,
                                phases: n,
                            };
                            let Some(s) = atlas.slot(font, key, atlas_mem) else {
                                missing += 1;
                                continue;
                            };
                            let Some(s) = s else { continue };
                            let (x, y) =
                                (ix.saturating_add(s.ink.left), iy.saturating_sub(s.ink.top));
                            let inside = |at: i32, len: u32, max: f32| {
                                at as f32 >= -SLACK && at as f32 + len as f32 <= max + SLACK
                            };
                            if !inside(x, s.ink.w, page.w) || !inside(y, s.ink.h, page.h) {
                                culled += 1;
                                continue;
                            }
                            w.glyph(Glyph {
                                x,
                                y,
                                page: s.page,
                                ax: s.ax,
                                ay: s.ay,
                                w: s.ink.w as u16,
                                h: s.ink.h as u16,
                            });
                        }
                    });
                }
            }
        }
        let dropped = w.dropped;
        let canvas = list.canvas.0;
        let scale = (scale * 100.0).round() as u32;
        let header = w.finish(Header {
            version: 0,
            entries: 0,
            body: 0,
            scale,
            width,
            height,
            generation: at.generation,
            canvas,
            glyphs: 0,
            atlas: at.atlas,
        });
        Encoded {
            header,
            dropped,
            culled,
            missing,
        }
    }

    /// The wire clip of the list's clip `c`, writing it and the clips
    /// around it first when they are not written yet.
    fn clip(&mut self, w: &mut Writer, list: &DisplayList, page: &Extent, c: u32) -> u16 {
        if c == 0 {
            return 0;
        }
        if let Some(id) = self.clips[c as usize] {
            return id;
        }
        self.chain.clear();
        let mut at = c;
        while at != 0 && self.clips[at as usize].is_none() {
            self.chain.push(at);
            at = list.clips[at as usize].parent;
        }
        let mut parent = if at == 0 {
            0
        } else {
            self.clips[at as usize].expect("written")
        };
        while let Some(n) = self.chain.pop() {
            let r = page.rect(&list.clips[n as usize].rect);
            let r = page.cut(&r).unwrap_or(Rect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            });
            parent = w.clip(parent, r);
            self.clips[n as usize] = Some(parent);
        }
        parent
    }
}
