//! A display list written in its wire form: the result passes the check
//! a compositor makes, and the glyphs it points at are in the atlas.

#![cfg(all(target_os = "macos", not(feature = "own")))]

mod common;

use common::{VIEW, parse, style};
use madcawl_layout::Layout;
use madcawl_paint::encode::{Encoded, Encoder, GlyphAtlas, Page};
use madcawl_paint::paint;
use madcawl_wire::atlas::Header as AtlasHeader;
use madcawl_wire::dlist::{self, Entries, HEADER_LEN};
use madcawl_wire::dlist_check::{AtlasShape, check};

struct Out {
    list: Vec<u8>,
    atlas: Vec<u8>,
    enc: Encoded,
    drawn: u64,
    shape: AtlasShape,
}

fn encode_with(html: &str, scale: f32, head: AtlasHeader) -> Out {
    let dom = parse(html);
    let styles = style(&dom);
    let mut l = Layout::new(&dom, &styles, VIEW.w, VIEW.h);
    let list = paint(&mut l, &dom, &styles, None);
    let mut atlas = vec![0u8; head.size as usize];
    head.write(&mut atlas);
    let mut list_buf = vec![0u8; 1 << 20];
    let mut e = Encoder::new(GlyphAtlas::new(head));
    let page = Page {
        scale,
        size: (VIEW.w, 400.0),
        generation: 9,
        atlas: 1,
    };
    let enc = e.encode(
        &list,
        &mut l.shaper().fonts,
        page,
        &mut atlas,
        &mut list_buf,
    );
    Out {
        list: list_buf,
        atlas,
        enc,
        drawn: e.atlas.drawn,
        shape: AtlasShape {
            pages: head.pages,
            side: head.side,
        },
    }
}

fn encode(html: &str, scale: f32) -> Out {
    encode_with(html, scale, AtlasHeader::new(512, 2))
}

fn raws(o: &Out) -> Vec<dlist::Raw<'_>> {
    let body = &o.list[HEADER_LEN..HEADER_LEN + o.enc.header.body as usize];
    Entries::new(body).map(|e| e.unwrap().1).collect()
}

#[test]
fn text_is_written_with_every_glyph_in_the_atlas() {
    let o = encode("<body style='margin:0;font-size:20px'>abba abba", 2.0);
    let h = check(&o.list, o.shape).expect("the list passes the compositor's check");
    assert_eq!(
        (h.scale, h.width, h.height, h.generation, h.atlas),
        (200, 400, 800, 9, 1)
    );
    assert_eq!(h.glyphs, 8, "eight letters, the space draws nothing");
    assert_eq!(o.enc.missing, 0);
    assert!(
        o.drawn <= 10,
        "a and b at no more than five positions each, each drawn once: {}",
        o.drawn
    );
    let run = raws(&o)
        .into_iter()
        .find(|r| r.kind == dlist::kind::GLYPHS)
        .unwrap();
    let (_, n, g) = run.run();
    for i in 0..n as usize {
        let gl = dlist::glyph_at(g, i).unwrap();
        let page = o.shape.side as usize * o.shape.side as usize;
        let at = madcawl_wire::atlas::PAGES_AT + gl.page as usize * page;
        let ink: u32 = (0..gl.h as usize)
            .flat_map(|y| (0..gl.w as usize).map(move |x| (y, x)))
            .map(|(y, x)| {
                u32::from(
                    o.atlas[at + (gl.ay as usize + y) * o.shape.side as usize + gl.ax as usize + x],
                )
            })
            .sum();
        assert!(ink > 0, "glyph {i} has coverage in the atlas");
        assert!(
            gl.y > 0 && gl.y < 60,
            "on the first line at scale 2: {}",
            gl.y
        );
    }
}

#[test]
fn clips_come_before_what_they_clip_and_nest() {
    let o = encode(
        "<body style='margin:0'><div style='overflow:hidden;width:50px;height:30px'>\
         <div style='overflow:hidden;width:80px;height:20px;background:red'></div></div>",
        1.0,
    );
    check(&o.list, o.shape).unwrap();
    let kinds: Vec<_> = raws(&o).iter().map(|r| (r.kind, r.clip)).collect();
    let rect = kinds
        .iter()
        .position(|k| k.0 == dlist::kind::RECT && k.1 > 0)
        .expect("a clipped rect");
    assert!(
        kinds[..rect].iter().any(|k| k.0 == dlist::kind::CLIP),
        "{kinds:?}"
    );
    let clip = raws(&o)
        .into_iter()
        .find(|r| r.kind == dlist::kind::CLIP)
        .unwrap()
        .rect();
    assert_eq!((clip.w, clip.h), (50.0, 30.0));
}

#[test]
fn a_placeholder_is_a_one_pixel_frame_and_what_lies_far_off_the_page_is_left_out() {
    let o = encode(
        "<body style='margin:0'><img width=40 height=30>\
         <div style='position:absolute;left:-20000px;width:10px;height:10px;background:blue'></div>",
        2.0,
    );
    check(&o.list, o.shape).unwrap();
    let sides: Vec<_> = raws(&o)
        .into_iter()
        .filter(|r| r.kind == dlist::kind::RECT && r.color() == [199, 199, 199, 255])
        .map(|r| r.rect())
        .map(|r| (r.w, r.h))
        .collect();
    assert_eq!(sides, [(80.0, 2.0), (80.0, 2.0), (2.0, 56.0), (2.0, 56.0)]);
    assert_eq!(o.enc.culled, 1);
}

#[test]
fn a_full_atlas_leaves_glyphs_out_and_the_list_stays_good() {
    let text = "The quick brown fox jumps over the lazy dog 0123456789 ".repeat(8);
    let o = encode_with(
        &format!("<body style='font-size:40px'>{text}"),
        2.0,
        AtlasHeader::new(256, 1),
    );
    check(&o.list, o.shape).expect("a list with glyphs left out still passes");
    assert!(o.enc.missing > 0);
}
