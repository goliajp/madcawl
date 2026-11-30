//! The compositor on the GPU: simple shapes come out exactly, and lists
//! of random entries, valid or broken, never crash it. A list that fails
//! the check is refused and the current one stays. A frame that covers
//! the most pixels the caps allow takes the GPU a bounded time, and the
//! pane then draws every other frame.

mod common;

use common::{Aligned, Rng};
use madcawl_compositor::{Compositor, DrawError, MAX_COVER, MAX_INSTANCES, View, read_back};
use madcawl_wire::atlas::Header as AtlasHeader;
use madcawl_wire::dlist::{Border, Glyph, Header, Rect};
use madcawl_wire::dlist_write::Writer;

fn header(w: u32, h: u32) -> Header {
    Header { version: 1, entries: 0, body: 0, scale: 100, width: w, height: h, generation: 1, canvas: [255, 255, 255, 255], glyphs: 0, atlas: 0 }
}

fn atlas(side: u32, pages: u32) -> Aligned {
    let head = AtlasHeader::new(side, pages);
    let mut a = Aligned::new(head.size as usize);
    head.write(a.bytes());
    a
}

#[test]
fn whole_pixel_shapes_and_glyphs_come_out_exactly() {
    let mut c = Compositor::system().expect("a GPU");
    let mut mem = atlas(256, 1);
    // a 3x2 glyph at (5, 7) on page 0: full, half and no coverage
    let row = 256;
    let base = madcawl_wire::atlas::PAGES_AT + 7 * row + 5;
    mem.bytes()[base..base + 3].copy_from_slice(&[255, 128, 0]);
    mem.bytes()[base + row..base + row + 3].copy_from_slice(&[255, 255, 255]);
    // SAFETY: the memory outlives the compositor's use of it
    unsafe { c.bind_atlas(0, mem.ptr(), mem.len()).unwrap() };
    let mut b = vec![0u8; 4096];
    let mut w = Writer::new(&mut b);
    w.rect(0, Rect { x: 2.0, y: 12.0, w: 4.0, h: 3.0 }, [255, 0, 0, 255]);
    w.rect(0, Rect { x: 10.0, y: 12.0, w: 2.0, h: 2.0 }, [0, 0, 255, 128]);
    w.run(0, [0, 128, 0, 255]);
    w.glyph(Glyph { x: 1, y: 22, page: 0, ax: 5, ay: 7, w: 3, h: 2 });
    w.finish(header(32, 64));
    let target = c.new_target(16, 16).unwrap();
    let view = View { scroll_x: 0, scroll_y: 10, width: 16, height: 16 };
    // SAFETY: the target is this compositor's, BGRA8, the view's size
    c.set_list(&b).unwrap();
    // SAFETY: the target is this compositor's, BGRA8, the view's size
    let stats = unsafe { c.draw(view, target.0) }.unwrap();
    assert_eq!((stats.instances, stats.cut), (3, false));
    // SAFETY: drawing is done
    let px = unsafe { read_back(target.0, 16, 16) };
    let at = |x: usize, y: usize| <[u8; 4]>::try_from(&px[(y * 16 + x) * 4..(y * 16 + x) * 4 + 4]).unwrap();
    assert_eq!(at(0, 0), [255, 255, 255, 255], "the canvas");
    assert_eq!(at(2, 2), [0, 0, 255, 255], "the red rect, scrolled up by 10, as BGRA");
    assert_eq!(at(6, 2), [255, 255, 255, 255], "just past it");
    let blue = at(10, 2);
    assert!(blue[0] == 255 && (126..=128).contains(&blue[1]), "half blue over white: {blue:?}");
    assert_eq!(at(1, 12), [0, 128, 0, 255], "full coverage");
    let half = at(2, 12);
    assert!((126..=129).contains(&half[0]) && (190..=192).contains(&half[1]), "half coverage: {half:?}");
    assert_eq!(at(3, 12), [255, 255, 255, 255], "no coverage");
    assert_eq!(at(3, 13), [0, 128, 0, 255]);
}

#[test]
fn a_bad_list_or_target_draws_nothing_and_says_why() {
    let mut c = Compositor::system().unwrap();
    let target = c.new_target(8, 8).unwrap();
    let view = View { scroll_x: 0, scroll_y: 0, width: 8, height: 8 };
    // SAFETY: as above
    assert!(matches!(unsafe { c.draw(view, target.0) }, Err(DrawError::NoList)));
    assert!(c.set_list(&[0; 10]).is_err());
    let mut b = vec![0u8; 256];
    let red = |b: &mut Vec<u8>| {
        let mut w = Writer::new(b);
        w.rect(0, Rect { x: 0.0, y: 0.0, w: 8.0, h: 8.0 }, [255, 0, 0, 255]);
        w.finish(header(8, 8));
    };
    red(&mut b);
    c.set_list(&b).unwrap();
    let wrong = View { width: 9, ..view };
    // SAFETY: as above
    assert!(matches!(unsafe { c.draw(wrong, target.0) }, Err(DrawError::Target(_))));
    // a glyph with no atlas bound fails the check, and the red list stays
    let glyph = |b: &mut Vec<u8>, atlas: u32| {
        let mut w = Writer::new(b);
        w.run(0, [0; 4]);
        w.glyph(Glyph { x: 0, y: 0, page: 0, ax: 0, ay: 0, w: 1, h: 1 });
        w.finish(Header { atlas, ..header(8, 8) });
    };
    glyph(&mut b, 0);
    assert!(c.set_list(&b).is_err());
    // with atlas 0 bound, a glyph on atlas 1 still fails
    let mem = atlas(256, 1);
    // SAFETY: the memory outlives the compositor's use of it
    unsafe { c.bind_atlas(0, mem.ptr(), mem.len()).unwrap() };
    glyph(&mut b, 1);
    assert!(c.set_list(&b).is_err());
    glyph(&mut b, 0);
    assert!(c.set_list(&b).is_ok());
    red(&mut b);
    c.set_list(&b).unwrap();
    glyph(&mut b, 1);
    assert!(c.set_list(&b).is_err());
    // SAFETY: as above
    unsafe { c.draw(view, target.0) }.unwrap();
    // SAFETY: drawing is done
    assert_eq!(unsafe { read_back(target.0, 8, 8) }[..4], [0, 0, 255, 255], "the last good list, red");
}

#[test]
fn a_frame_at_the_cover_cap_takes_the_gpu_a_bounded_time_and_the_next_is_skipped() {
    let mut c = Compositor::system().unwrap();
    // a pane of 3000 by 2000 pixels, as a large pane on a screen of twice the pixels
    let (w, h) = (3000u32, 2000u32);
    let target = c.new_target(w, h).unwrap();
    let view = View { scroll_x: 0, scroll_y: 0, width: w, height: h };
    let mut b = vec![0u8; 1 << 20];
    let mut wr = Writer::new(&mut b);
    // quads (solid borders' sides) and translucent rects, each the whole view, well past the cap
    for i in 0..200 {
        let r = Rect { x: 0.0, y: 0.0, w: w as f32, h: h as f32 };
        match i % 2 {
            0 => wr.rect(0, r, [10, 20, 30, 100]),
            _ => wr.border(0, &Border { rect: r, widths: [1000.0; 4], colors: [[30, 20, 10, 100]; 4], lines: [0; 4] }),
        }
    }
    wr.finish(header(w, h));
    c.set_list(&b).unwrap();
    let mut slowest = std::time::Duration::ZERO;
    for _ in 0..5 {
        // SAFETY: as above
        let s = unsafe { c.draw(view, target.0) }.unwrap();
        assert!(s.cut && !s.skipped, "{s:?}");
        assert!(s.cover <= MAX_COVER, "{s:?}");
        slowest = slowest.max(s.gpu);
        // SAFETY: as above
        let next = unsafe { c.draw(view, target.0) }.unwrap();
        assert!(next.skipped, "a cut frame makes the pane draw every other frame");
    }
    eprintln!("a frame at the cover cap, {w}x{h}: {:.2} ms on the GPU at the slowest of five", slowest.as_secs_f64() * 1e3);
    assert!(slowest < std::time::Duration::from_millis(50), "{slowest:?}");
    // the most instances, each a pixel, take a bounded time too
    let mut b = vec![0u8; 8 << 20];
    let mut wr = Writer::new(&mut b);
    for i in 0..MAX_INSTANCES + 10 {
        let (x, y) = ((i % 3000) as f32, (i / 3000) as f32);
        wr.rect(0, Rect { x, y, w: 1.0, h: 1.0 }, [0, 0, 0, 255]);
    }
    wr.finish(header(w, h));
    c.set_list(&b).unwrap();
    // SAFETY: as above
    let s = unsafe { c.draw(view, target.0) }.unwrap();
    assert_eq!((s.instances, s.cut), (MAX_INSTANCES, true));
    eprintln!("{} one-pixel instances: {:.2} ms on the GPU", s.instances, s.gpu.as_secs_f64() * 1e3);
}

/// A list of random entries of every kind, within the check's bounds
/// mostly, at its edges sometimes.
fn random_list(r: &mut Rng, (w, h): (u32, u32), side: u16) -> Vec<u8> {
    let mut b = vec![0u8; 1 << 16];
    let mut wr = Writer::new(&mut b);
    let (fw, fh) = (w as f32, h as f32);
    let mut clips = 0u16;
    for _ in 0..r.below(200) {
        let rect = |r: &mut Rng| {
            let x = r.f32_in(-4096.0, fw);
            let y = r.f32_in(-4096.0, fh);
            // a margin under the slack, so rounding never takes an edge past it
            Rect { x, y, w: r.f32_in(0.0, fw + 4000.0 - x), h: r.f32_in(0.0, fh + 4000.0 - y) }
        };
        let clip = r.below(u64::from(clips) + 1) as u16;
        let color = [r.next() as u8, r.next() as u8, r.next() as u8, r.next() as u8];
        match r.below(4) {
            0 => clips = wr.clip(clip, rect(r)).max(clips),
            1 => wr.rect(clip, rect(r), color),
            2 => {
                let widths = [0; 4].map(|_: u8| r.f32_in(0.0, fw.max(fh)));
                let lines = [0; 4].map(|_: u8| r.below(8) as u8);
                wr.border(clip, &Border { rect: rect(r), widths, colors: [color; 4], lines });
            }
            _ => {
                wr.run(clip, color);
                for _ in 0..r.below(40) {
                    let (gw, gh) = (1 + r.below(u64::from(side)) as u16, 1 + r.below(u64::from(side)) as u16);
                    let ax = r.below(u64::from(side - gw) + 1) as u16;
                    let ay = r.below(u64::from(side - gh) + 1) as u16;
                    let x = r.below(u64::from(w) + 8192) as i32 - 4096;
                    let y = r.below(u64::from(h) + 8192) as i32 - 4096;
                    let x = x.min(w as i32 + 4096 - i32::from(gw));
                    let y = y.min(h as i32 + 4096 - i32::from(gh));
                    wr.glyph(Glyph { x, y, page: r.below(2) as u16, ax, ay, w: gw, h: gh });
                }
            }
        }
    }
    let h = wr.finish(header(w, h));
    b.truncate(64 + h.body as usize);
    b
}

#[test]
fn random_lists_valid_or_broken_never_crash_it() {
    let mut c = Compositor::system().unwrap();
    let mut mem = atlas(256, 2);
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    for b in mem.bytes()[madcawl_wire::atlas::PAGES_AT..].iter_mut() {
        *b = r.next() as u8;
    }
    // SAFETY: as above
    unsafe { c.bind_atlas(0, mem.ptr(), mem.len()).unwrap() };
    let target = c.new_target(64, 48).unwrap();
    let (mut drawn, mut refused) = (0, 0);
    for i in 0..1500 {
        let mut list = random_list(&mut r, (300, 2000), 256);
        if i % 2 == 1 {
            for _ in 0..1 + r.below(6) {
                let at = r.below(list.len() as u64) as usize;
                list[at] ^= 1 << r.below(8);
            }
        }
        let view = View { scroll_x: r.below(300) as i32 - 50, scroll_y: r.below(2100) as i32 - 50, width: 64, height: 48 };
        match c.set_list(&list) {
            Ok(_) => {
                drawn += 1;
                // SAFETY: as above
                let s = unsafe { c.draw(view, target.0) }.unwrap_or_else(|e| panic!("list {i}: {e}"));
                assert!(s.instances <= c.limits.max_instances);
            }
            // only a list with flipped bits may fail the check
            Err(_) if i % 2 == 1 => refused += 1,
            Err(e) => panic!("list {i}: {e}"),
        }
    }
    eprintln!("random lists: {drawn} drawn, {refused} refused");
    assert!(refused > 0, "some broken ones are refused");
}
