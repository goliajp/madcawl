//! A pane across its display end's restart and its content process's
//! end: kept after a hang-up and claimed by the next display end with a
//! new display channel to the same process, told of when its process
//! ends, and closed when asked.

// serving, the agent tree and the reference tests are built only over CoreText and CoreGraphics
#![cfg(all(target_os = "macos", not(feature = "own")))]

mod display_end;

use std::os::unix::net::UnixStream;

const EXE: &str = env!("CARGO_BIN_EXE_madcawl-shell");

use madcawl_wire::host::{self, PaneClaim, PaneLost, PaneOpened};
use display_end::{Host, Link, alive, attach, display_end, open_pane, within_5s};

unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

#[test]
fn a_pane_is_kept_after_a_hang_up_and_claimed_on_a_new_channel_to_the_same_process() {
    let h = Host::start("keep", &[]);
    let mut d = display_end(&h);
    let (opened, ch) = open_pane(&mut d, &h.page(), (320, 200), 100);
    let mut pane = attach(ch, (320, 200), 100, 1);
    pane.commit(None);
    drop(pane);
    drop(d);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(alive(opened.pid), "the pane's content process is kept");
    let mut d = display_end(&h);
    d.send(&PaneClaim { session: 21, page: opened.page }.frame());
    let f = d.next();
    let again = PaneOpened::from_frame(&f).unwrap_or_else(|e| panic!("{e}: {:?}", host::refusal(&f)));
    assert_eq!(again, PaneOpened { session: 21, page: opened.page, pid: opened.pid });
    assert_eq!(d.fds.len(), 1, "a new display channel comes with the answer");
    let mut ch = Link::new(UnixStream::from(d.fds.remove(0)));
    let a = ch.hello(madcawl_wire::display::kind::HELLO, madcawl_wire::display::RANGE, None);
    assert_eq!(a.version, Some(madcawl_wire::display::RANGE.cur));
    let mut pane = attach(ch, (640, 400), 200, 2);
    let c = pane.commit(None);
    assert_eq!((c.dirty.w, c.dirty.h, c.doc_width), (640, 400, 320), "the same page, drawn for the new display end");
    // the connection the claim came on is served on: the pane closes when asked
    d.send(&host::pane_close(opened.page));
    assert!(within_5s(|| !alive(opened.pid)), "the pane's content process ended with the pane");
}

#[test]
fn a_claim_of_a_pane_the_host_does_not_keep_is_refused_and_the_connection_goes_on() {
    let h = Host::start("noclaim", &[]);
    let mut d = display_end(&h);
    d.send(&PaneClaim { session: 1, page: 4242 }.frame());
    let r = d.next();
    assert_eq!(host::refusal(&r).map(|(c, _)| c), Some(14), "{r:?}");
    let (opened, _ch) = open_pane(&mut d, &h.page(), (100, 100), 100);
    assert!(opened.pid > 1);
}

#[test]
fn a_pane_whose_content_process_ends_is_told_of_and_the_others_go_on() {
    let h = Host::start("lost", &[]);
    let mut d = display_end(&h);
    let (first, ch1) = open_pane(&mut d, &h.page(), (100, 100), 100);
    let (second, ch2) = open_pane(&mut d, &h.page(), (100, 100), 100);
    let mut a = attach(ch1, (100, 100), 100, 1);
    a.commit(None);
    let mut b = attach(ch2, (100, 100), 100, 1);
    b.commit(None);
    // SAFETY: a content process of this test's host, by the pid it reported
    unsafe { kill(first.pid, 9) };
    let f = d.next();
    let lost = PaneLost::from_frame(&f).unwrap_or_else(|e| panic!("{e}: {f:?}"));
    assert_eq!((lost.session, lost.page), (9, first.page));
    assert!(lost.why.contains("signal 9"), "{}", lost.why);
    assert!(alive(second.pid), "the other pane's process goes on");
    // the other pane still draws, and the lost one opens again as a new page
    b.ch.send(&madcawl_wire::display::released(b.last));
    let (again, _ch) = open_pane(&mut d, &h.page(), (100, 100), 100);
    assert!(again.pid != first.pid && again.page != first.page, "{again:?}");
}
