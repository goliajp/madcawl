//! The same pages drawn by the CPU raster and by the GPU compositor, read
//! back and compared pixel by pixel: a fixed corpus of pages covering
//! text in several sizes and styles, backgrounds and translucency, every
//! border style, nested clips, replaced placeholders and a long page
//! scrolled, each at scale 1 and 2.
//!
//! The two do not draw through the same code. Text: the raster lets
//! CoreGraphics place each glyph, the compositor places a bitmap drawn
//! at the same subpixel position; they agree to a level or two. Borders:
//! the raster strokes dashes and round dots, the compositor draws quads
//! and discs with coverage worked out per pixel, so their edges differ a
//! little more. A page passes when at most [`FAR_SHARE`] of its pixels
//! differ by more than [`NEAR`] in any channel.

mod common;

use common::Aligned;
use madcawl_compositor::{Compositor, View, read_back};
use madcawl_css::style::{Device, style_document};
use madcawl_dom::Dom;
use madcawl_html::{DocumentParser, Options, Source, Step};
use madcawl_layout::Layout;
use madcawl_paint::encode::{Encoder, GlyphAtlas, Page};
use madcawl_paint::{Raster, RectF, paint};
use madcawl_wire::atlas::Header as AtlasHeader;

/// A channel difference up to this is the same pixel.
const NEAR: u8 = 8;
/// The most pixels of a view that may differ by more.
const FAR_SHARE: f64 = 0.01;
const VIEW_W: f32 = 320.0;
const VIEW_H: f32 = 240.0;

const PAGES: &[(&str, &str)] = &[
    ("text", "<body style='margin:8px;color:#222'><p style='font-size:13px'>The quick brown fox jumps over the lazy dog, 0123456789.</p>\
      <p style='font-size:17px;font-weight:bold'>Bold seventeen pixels <i>and italic</i> text.</p>\
      <p style='font-size:24px;color:rgb(20,90,200)'>Blue twenty-four</p>\
      <p style='font-size:11px;text-decoration:underline'>Small underlined words <s>struck</s> and plain.</p>"),
    ("boxes", "<body style='margin:0'><div style='width:100.5px;height:40.25px;background:#c33'></div>\
      <div style='position:absolute;left:30.3px;top:20.7px;width:80px;height:60px;background:rgba(0,0,255,0.5)'></div>\
      <div style='margin:10px;width:150px;height:30px;background:#3a3;opacity:0.6'></div>\
      <div style='float:left;width:33.3px;height:33.3px;background:#fc0'></div><div style='height:50px;background:#eee'></div>"),
    ("borders", "<body style='margin:4px'>\
      <div style='border:3px solid #a00;width:60px;height:20px;display:inline-block'></div>\
      <div style='border:3px dashed #0a0;width:60px;height:20px;display:inline-block'></div>\
      <div style='border:4px dotted #00a;width:60px;height:20px;display:inline-block'></div>\
      <div style='border:6px double #333;width:60px;height:20px;display:inline-block'></div>\
      <div style='border:6px groove #c80;width:60px;height:20px;display:inline-block'></div>\
      <div style='border:6px ridge #c80;width:60px;height:20px;display:inline-block'></div>\
      <div style='border:5px inset #888;width:60px;height:20px;display:inline-block'></div>\
      <div style='border:5px outset #888;width:60px;height:20px;display:inline-block'></div>\
      <div style='border-style:solid;border-width:1px 4px 7px 2px;border-color:red green blue orange;width:70px;height:30px'></div>"),
    ("clips", "<body style='margin:0'><div style='overflow:hidden;width:120px;height:50px;background:#ddd'>\
      <div style='width:300px;font-size:20px'>clipped text that runs past the box edge</div>\
      <div style='overflow:hidden;width:60px;height:12px;background:#9cf'><div style='height:40px;background:#f60;margin-left:20px'></div></div></div>"),
    ("replaced", "<body style='margin:10px'><img width=50 height=40> <img width=23 height=17> text after <img width=80 height=12>"),
];

fn long_page() -> String {
    let mut s = String::from("<body style='margin:8px;font-size:15px'>");
    for i in 0..120 {
        s.push_str(&format!("<p style='margin:2px 0;background:rgb({},{},240)'>Line {i} of a long page, scrolled by the compositor.</p>", 200 + i % 50, 255 - i));
    }
    s
}

fn parse(html: &str) -> Dom {
    let mut p = DocumentParser::new(Dom::new, Options::default(), Source::default());
    p.feed(html.as_bytes());
    p.end();
    assert_eq!(p.run(), Step::Done);
    p.into_sink()
}

/// How the GPU's picture differs from the CPU's: pixels past `NEAR`, the
/// largest channel difference.
fn compare(name: &str, html: &str, scale: f32, scroll_dev: i32, c: &mut Compositor) -> (usize, u8, usize) {
    let dom = parse(html);
    let styles = style_document(&dom, Device::default(), &mut |_| None);
    let mut layout = Layout::new(&dom, &styles, VIEW_W, VIEW_H);
    let list = paint(&mut layout, &dom, &styles, None);
    let doc_h = list.entries.iter().map(|e| e.bounds.bottom()).fold(VIEW_H, f32::max);
    let scroll = scroll_dev as f32 / scale;
    let raster = Raster { view: RectF { x: 0.0, y: scroll, w: VIEW_W, h: VIEW_H }, scale };
    let cpu = raster.draw(&list, &mut layout.shaper().fonts);
    let head = AtlasHeader::new(1024, 4);
    let mut mem = Aligned::new(head.size as usize);
    head.write(mem.bytes());
    let mut enc = Encoder::new(GlyphAtlas::new(head));
    let mut buf = vec![0u8; 8 << 20];
    let page = Page { scale, size: (VIEW_W, doc_h), generation: 1, atlas: 1 };
    let e = enc.encode(&list, &mut layout.shaper().fonts, page, mem.bytes(), &mut buf);
    assert_eq!((e.dropped, e.missing), (0, 0), "{name}: everything made it into the list");
    // SAFETY: the memory outlives the draw; the target is the compositor's and the view's size
    let gpu = unsafe {
        c.bind_atlas(1, mem.ptr(), mem.len()).unwrap();
        c.set_list(&buf).unwrap_or_else(|err| panic!("{name}: {err}"));
        let (w, h) = (cpu.width as u32, cpu.height as u32);
        let target = c.new_target(w, h).unwrap();
        let view = View { scroll_x: 0, scroll_y: scroll_dev, width: w, height: h };
        let s = c.draw(view, target.0).unwrap_or_else(|err| panic!("{name}: {err}"));
        assert!(!s.cut && !s.skipped, "{name}: {s:?}");
        let px = read_back(target.0, w, h);
        c.unbind_atlases();
        px
    };
    // MADCAWL_REFTEST_OUT names a directory to keep both pictures in, to look at
    if let Ok(dir) = std::env::var("MADCAWL_REFTEST_OUT") {
        let at = |side: &str| std::path::Path::new(&dir).join(format!("{name}-{scale}x-{scroll_dev}-{side}.png"));
        madcawl_paint::raster::write_png(&cpu, &at("cpu")).unwrap();
        let gpu_bm = madcawl_paint::Bitmap { width: cpu.width, height: cpu.height, data: gpu.clone() };
        madcawl_paint::raster::write_png(&gpu_bm, &at("gpu")).unwrap();
    }
    let (mut far, mut max) = (0usize, 0u8);
    for (a, b) in cpu.data.as_chunks::<4>().0.iter().zip(gpu.as_chunks::<4>().0) {
        let d = (0..4).map(|i| a[i].abs_diff(b[i])).max().unwrap();
        max = max.max(d);
        far += usize::from(d > NEAR);
    }
    (far, max, cpu.width * cpu.height)
}

#[test]
fn the_gpu_draws_each_page_as_the_cpu_does() {
    let mut c = Compositor::system().expect("a GPU");
    let long = long_page();
    let mut cases: Vec<(&str, &str, f32, i32)> = Vec::new();
    for &(name, html) in PAGES {
        cases.extend([(name, html, 1.0, 0), (name, html, 2.0, 0)]);
    }
    cases.extend([("long", long.as_str(), 1.0, 0), ("long", long.as_str(), 1.0, 777), ("long", long.as_str(), 2.0, 1555)]);
    let mut failed = Vec::new();
    for (name, html, scale, scroll) in cases {
        let (far, max, all) = compare(name, html, scale, scroll, &mut c);
        let share = far as f64 / all as f64;
        eprintln!("reftest {name} scale {scale} scroll {scroll}: {far} of {all} pixels past {NEAR} ({:.3}%), max diff {max}", share * 100.0);
        if share > FAR_SHARE {
            failed.push(format!("{name}@{scale}x+{scroll}"));
        }
    }
    assert!(failed.is_empty(), "past the tolerance: {failed:?}");
}
