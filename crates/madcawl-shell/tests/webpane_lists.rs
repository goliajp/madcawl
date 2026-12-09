//! A pane drawn from display lists end to end: a display end agreed on
//! version 4 gives list buffers and an atlas, the content process writes
//! the whole page's list and its glyphs there, the list passes the
//! compositor's check, and the compositor draws it on the GPU as the
//! content process draws the same pane in pixels: at most 1% of the
//! pixels differ by more than 8 in a channel (edges: the two draw by
//! different code). The display end holds the list it shows; when the
//! atlas glyphs go to is full the content process moves to the other,
//! never touches the one a held list names, and a pane at rest sends
//! nothing and wakes no process. A display end agreed on version 3
//! cannot ask for lists.

// serving, the agent tree and the reference tests are built only over CoreText and CoreGraphics
#![cfg(all(target_os = "macos", not(feature = "own")))]

mod display_end;

use std::os::fd::AsFd as _;
use std::time::Duration;

use display_end::{Host, Link, attach, display_end, open_pane, open_pane_at};
use madcawl_compositor::{Compositor, View, read_back};
use madcawl_shell::rusage::usage_of;
use madcawl_wire::atlas::Header as AtlasHeader;
use madcawl_wire::display::{self, Commit, released};
use madcawl_wire::display_list::ListSurface;
use madcawl_wire::dlist::Header;
use madcawl_wire::dlist_check::{AtlasShape, check};
use madcawl_wire::input::visible;
use madcawl_wire::os::{self, Mapping};

const EXE: &str = env!("CARGO_BIN_EXE_madcawl-shell");

struct ListPane {
    ch: Link,
    surface: ListSurface,
    maps: Vec<Mapping>,
    atlases: Vec<(Mapping, AtlasShape)>,
    last: u64,
    /// The address the last commit carried, if it carried one
    url: Option<String>,
}

static EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1000);

/// Makes two list buffers and two atlases of `atlas`'s shape (its
/// stated size `stated` bytes) for a viewport of `px` device pixels and
/// sends them.
fn attach_lists_as(ch: Link, (w, h): (u32, u32), scale: u32, atlas: AtlasHeader, stated: u64) -> ListPane {
    let bytes = 4u64 << 20;
    let (mut fds, mut maps, mut atlases) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..2 {
        let fd = os::shm_create(bytes).unwrap();
        maps.push(Mapping::map(fd.as_fd(), bytes).unwrap());
        fds.push(fd);
    }
    for _ in 0..2 {
        let afd = os::shm_create(stated).unwrap();
        let mut am = Mapping::map(afd.as_fd(), stated).unwrap();
        atlas.write(am.bytes_mut());
        fds.push(afd);
        atlases.push((am, AtlasShape { pages: atlas.pages, side: atlas.side }));
    }
    let epoch = EPOCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let surface = ListSurface { epoch, scale, width: w, height: h, lists: vec![bytes; 2], atlases: [stated; 2] };
    let borrowed: Vec<_> = fds.iter().map(|f| f.as_fd()).collect();
    ch.send_fds(&surface.frame(), &borrowed);
    ListPane { ch, surface, maps, atlases, last: 0, url: None }
}

fn attach_lists(ch: Link, px: (u32, u32), scale: u32, atlas: AtlasHeader) -> ListPane {
    attach_lists_as(ch, px, scale, atlas, atlas.size)
}

impl ListPane {
    /// The next commit, checked as the display end checks it while it
    /// shows the list in buffer `reading`, and the header of the list it
    /// names, checked against the atlas the list names.
    fn commit(&mut self, reading: Option<u32>) -> (Commit, Header) {
        let f = self.ch.next();
        self.url = f.get_str(madcawl_wire::tag::URL).map(str::to_owned);
        let c = Commit::from_frame(&f).unwrap();
        self.surface.check(&c, self.last, reading).unwrap();
        self.last = c.seq;
        let list = self.maps[c.buffer as usize].bytes();
        let a = madcawl_wire::dlist::atlas_of(list).unwrap() as usize;
        let head = check(list, self.atlases[a].1).expect("the list passes the check");
        (c, head)
    }

    /// The compositor drawing from this pane's atlases.
    fn bind(&self, gpu: &mut Compositor) {
        for (i, (m, _)) in self.atlases.iter().enumerate() {
            // SAFETY: the atlases stay mapped while the pane lives, longer than every draw of these tests
            unsafe { gpu.bind_atlas(i, m.as_ptr(), m.len()).unwrap() };
        }
    }
}

#[test]
fn a_list_pane_draws_on_the_gpu_what_a_pixel_pane_draws() {
    let h = Host::start("lists", &[]);
    let mut d = display_end(&h);
    let mut gpu = Compositor::system().expect("a GPU");
    for scale in [100u32, 200] {
        let px = (640 * scale / 100, 400 * scale / 100);
        let (_, ch) = open_pane(&mut d, &h.page(), (640, 400), scale);
        let mut pixels = attach(ch, px, scale, 2);
        let want = pixels.commit(None);
        let (_, ch) = open_pane(&mut d, &h.page(), (640, 400), scale);
        let mut lists = attach_lists(ch, px, scale, AtlasHeader::new(1024, 4));
        let (c, head) = lists.commit(None);
        assert_eq!((c.dirty.w, c.dirty.h, c.doc_width), (px.0, px.1, 640));
        assert_eq!((head.generation, head.scale, head.width, head.atlas), (c.seq, scale, px.0, 0));
        assert!(head.glyphs > 20, "the page's text is in the list: {}", head.glyphs);
        lists.bind(&mut gpu);
        // the compositor copies the list before it reads it: the content process may write the buffer at any time
        gpu.set_list(lists.maps[c.buffer as usize].bytes()).unwrap();
        // SAFETY: the target is the compositor's, the view's size
        let drawn = unsafe {
            let target = gpu.new_target(px.0, px.1).unwrap();
            let view = View { scroll_x: 0, scroll_y: 0, width: px.0, height: px.1 };
            gpu.draw(view, target.0).unwrap();
            read_back(target.0, px.0, px.1)
        };
        gpu.unbind_atlases();
        let mut far = 0usize;
        for y in 0..px.1 as usize {
            for x in 0..px.0 as usize {
                let a = pixels.pixel(want.buffer as usize, x, y);
                let at = (y * px.0 as usize + x) * 4;
                far += usize::from((0..4).any(|i| a[i].abs_diff(drawn[at + i]) > 8));
            }
        }
        let all = (px.0 * px.1) as usize;
        eprintln!("list pane at scale {scale}: {far} of {all} pixels differ by more than 8");
        assert!(far * 100 <= all, "at scale {scale}, {far} of {all} pixels differ");
        lists.ch.send(&released(c.seq));
    }
}

/// Process `pid`'s CPU time and wakeups.
fn cpu(pid: i32) -> (u64, u64) {
    let u = usage_of(pid).unwrap();
    (u.cpu_ns, u.interrupt_wakeups)
}

/// A page whose glyphs, at scale 2, do not fit an atlas of one 256 px page.
const BIG: &str = "<body style='margin:0;font-size:64px'>ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz";

#[test]
fn a_full_atlas_moves_glyphs_to_the_other_and_a_pane_at_rest_sends_nothing() {
    let h = Host::start("lists-full", &[]);
    std::fs::write(h.dir.join("big.html"), BIG).unwrap();
    let mut d = display_end(&h);
    let (opened, ch) = open_pane(&mut d, &h.dir.join("big.html").display().to_string(), (640, 400), 200);
    let mut lists = attach_lists(ch, (1280, 800), 200, AtlasHeader::new(256, 1));
    // the first list: the atlas glyphs go to fills, the other is emptied and the list written there
    let (c1, h1) = lists.commit(None);
    assert_eq!(h1.atlas, 1, "moved to the other atlas");
    assert!(lists.url.as_deref().is_some_and(|u| u.ends_with("big.html")), "the first commit says where the page is: {:?}", lists.url);
    let shown_on = lists.atlases[1].0.bytes().to_vec();
    // the display end shows c1 and holds it; something makes the page drawn again
    lists.ch.send(&visible(false));
    lists.ch.send(&visible(true));
    let (c2, h2) = lists.commit(Some(c1.buffer));
    assert_eq!(h2.atlas, 0, "atlas 1 is full and atlas 0 is named by no held list");
    assert_eq!(lists.url, None, "the address is not said again while it is the same");
    assert!(lists.atlases[1].0.bytes() == shown_on.as_slice(), "the atlas the held list names is not touched");
    // the display end shows c2 and lets c1 go; nothing is owed
    lists.ch.send(&released(c1.seq));
    lists.ch.s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut b = [0u8; 64];
    let quiet = std::io::Read::read(&mut lists.ch.s, &mut b);
    assert!(quiet.is_err(), "nothing sent at rest: {quiet:?}");
    let mut gpu = Compositor::system().expect("a GPU");
    lists.bind(&mut gpu);
    gpu.set_list(lists.maps[c2.buffer as usize].bytes()).unwrap();
    // at rest, holding c2, the content process does not run
    std::thread::sleep(Duration::from_millis(500));
    let window = || {
        let before = cpu(opened.pid);
        std::thread::sleep(Duration::from_secs(10));
        let after = cpu(opened.pid);
        (after.0 - before.0, after.1 - before.1)
    };
    // as for a pixel pane, the first ten seconds may hold the system ending its drawing threads
    let first = window();
    eprintln!("list pane, the first 10 s at rest: {} ns, {} wakeups", first.0, first.1);
    assert!(first.1 <= 2, "the content process woke more than twice: {first:?}");
    let second = window();
    eprintln!("list pane, the next 10 s at rest: {} ns, {} wakeups", second.0, second.1);
    assert_eq!(second, (0, 0), "the content process ran while the pane was at rest");
    drop(lists);
}

#[test]
fn a_version_3_display_end_cannot_ask_for_lists() {
    let h = Host::start("lists-v3", &[]);
    let mut d = display_end(&h);
    let v3 = madcawl_wire::Range::new(2, 3);
    let (_, ch, version) = open_pane_at(&mut d, &h.page(), (320, 200), 100, v3);
    assert_eq!(version, Some(3));
    let mut lists = attach_lists(ch, (320, 200), 100, AtlasHeader::new(256, 1));
    let mut b = [0u8; 64];
    assert_eq!(std::io::Read::read(&mut lists.ch.s, &mut b).unwrap(), 0, "a list surface breaks the version 3 protocol");
}

#[test]
fn a_list_surface_with_a_bad_atlas_closes_the_channel() {
    let h = Host::start("lists-bad", &[]);
    let mut d = display_end(&h);
    let (_, ch) = open_pane(&mut d, &h.page(), (320, 200), 100);
    assert_eq!(display::RANGE.cur, 4);
    let mut head = AtlasHeader::new(256, 2);
    head.pages = 3;
    let mut lists = attach_lists_as(ch, (320, 200), 100, head, AtlasHeader::needed(256, 2));
    let mut b = [0u8; 64];
    assert_eq!(std::io::Read::read(&mut lists.ch.s, &mut b).unwrap(), 0, "an atlas header that states more than there is");
}
