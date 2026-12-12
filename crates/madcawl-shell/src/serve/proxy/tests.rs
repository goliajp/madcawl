use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use madcawl_agent::{Frame, kind, tag};
use madcawl_net::wire as netw;

use super::Proxy;
use super::content::Content;
use crate::serve::conn::PageState;
use crate::serve::link::{internal, read_until, write};
use crate::serve::net::partition_of;
use crate::serve::netctl::Control;
use crate::serve::netproc::Process;
use crate::serve::{AuditLog, Config, Net, Shared, code};

unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

/// A test's directory, removed with it.
pub(super) struct Dir(pub PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A host's shared state, with a network service on a thread when `net`.
pub(super) fn shared(name: &str, net: bool, with: impl FnOnce(&mut Config)) -> (Shared, Dir) {
    let d = std::env::temp_dir().join(format!("mc-proxy-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut c = Config::new(d.join("s"));
    with(&mut c);
    let log = AuditLog::open(&d.join("audit.log")).unwrap();
    let net = net.then(|| Arc::new(Net::start(&d.join("s.net"), None, 8).unwrap()));
    (Shared::new(c, log, net, "run".into(), None), Dir(d))
}

fn page(id: u32) -> PageState {
    PageState { id, width: 800, height: 600, y: 0, url: "file:///a.html".into() }
}

fn code_of(f: &Frame) -> Option<u64> {
    (f.kind == kind::ERROR).then(|| f.get_num(tag::CODE)).flatten()
}

#[test]
fn a_content_process_gets_registrations_only_in_its_own_sessions_partition() {
    let (s, _dir) = shared("partition", true, |_| {});
    let net = s.net.clone().unwrap();
    let (mut one, mut two) = (Proxy::new(1, &s), Proxy::new(2, &s));
    let theirs = two.answer(&Frame::new(internal::NET_REGISTER)).unwrap();
    let theirs = theirs.field(tag::DATA).unwrap().to_vec();
    // session 1's process names session 2's partition, then the profile's,
    // then asks for session 2's partition to be dropped in the old form
    let drop_two = netw::Frame::new(netw::kind::PARTITION_DROP).num(netw::tag::PARTITION, partition_of(2));
    let mut encoded = Vec::new();
    drop_two.encode(&mut encoded);
    for q in [
        Frame::new(internal::NET_REGISTER).num(netw::tag::PARTITION, partition_of(2)),
        Frame::new(internal::NET_REGISTER).num(netw::tag::PARTITION, 0),
        Frame::new(internal::NET_REGISTER).bytes(tag::DATA, &encoded),
    ] {
        let r = one.answer(&q).unwrap();
        assert_eq!(r.kind, kind::RESULT, "{r:?}");
    }
    assert_eq!(one.tokens.len(), 3);
    assert!(net.unregister(&theirs).unwrap(), "session 2's registration is still there");
    let theirs = two.answer(&Frame::new(internal::NET_REGISTER)).unwrap().field(tag::DATA).unwrap().to_vec();
    let release = Frame::new(internal::NET_RELEASE).bytes(tag::DATA, &theirs);
    assert_eq!(code_of(&one.answer(&release).unwrap()), Some(code::REFUSED), "another session's token");
    assert_eq!(two.answer(&release).unwrap().kind, kind::RESULT);
    for k in [internal::RESTORE, internal::STATE, internal::END, 248, 300] {
        assert_eq!(code_of(&one.answer(&Frame::new(k)).unwrap()), Some(code::REFUSED), "kind {k}");
    }
    assert!(one.answer(&Frame::new(internal::DISPLAY_HEARD)).is_none(), "a notice, answered with nothing");
    // session 1's three registrations were all in its own partition
    let dropped = net.end_session(1).unwrap();
    assert!(dropped, "session 1's partition was opened");
    for t in one.tokens.keys() {
        assert!(!net.unregister(t).unwrap(), "dropped with session 1's partition");
    }
}

#[test]
fn only_the_sessions_own_pages_are_taken_from_its_process_or_given_back() {
    let (s, _dir) = shared("owners", false, |_| {});
    s.owners.lock().unwrap().insert(7, 2);
    s.pages.store(1, Ordering::SeqCst);
    let mut p = Proxy::new(1, &s);
    let mine = p.new_page().get_num(tag::PAGE).unwrap() as u32;
    assert_eq!(s.pages.load(Ordering::SeqCst), 2);
    p.adopt(vec![page(7), page(mine), page(mine), page(99)]);
    assert_eq!(p.pages, [page(mine)], "another session's page, a duplicate and an unknown number are not taken");
    p.release(7);
    p.release(99);
    assert_eq!(s.owners.lock().unwrap().get(&7), Some(&2));
    assert_eq!(s.pages.load(Ordering::SeqCst), 2, "nothing given back for pages not the session's");
    p.adopt(Vec::new());
    p.release(mine);
    assert_eq!(s.pages.load(Ordering::SeqCst), 1, "its own page given back once");
    assert!(!s.owners.lock().unwrap().contains_key(&mine));
}

#[test]
fn the_host_holds_a_session_to_its_page_limit() {
    let (s, _dir) = shared("cap", false, |c| c.max_pages = 2);
    let mut p = Proxy::new(1, &s);
    assert!(p.new_page().get_num(tag::PAGE).is_some());
    p.adopt(Vec::new());
    p.new_page();
    p.new_page();
    let r = p.new_page();
    assert_eq!(code_of(&r), Some(code::TOO_MANY_PAGES), "{r:?}");
    assert_eq!(s.pages.load(Ordering::SeqCst), 2);
}

#[test]
fn a_process_that_answers_but_hangs_on_its_page_list_is_killed_and_replaced() {
    let (s, _dir) = shared("hung", false, |c| {
        c.hang = Duration::from_millis(300);
        c.isolate = Some(PathBuf::from("/usr/bin/true"));
    });
    let (host, mut fake) = UnixStream::pair().unwrap();
    let sleeper = std::process::Command::new("/bin/sleep").arg("30").spawn().unwrap();
    let pid = sleeper.id() as i32;
    let mut p = Proxy::new(1, &s);
    p.child = Some(Content::fake(sleeper, host));
    let t = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        let req = read_until(&mut fake, &mut buf, deadline).unwrap().unwrap();
        assert_eq!(req.kind, kind::PAGES);
        write(&mut fake, &Frame::new(kind::RESULT).str(tag::TEXT, "no pages open\n")).unwrap();
        let state = read_until(&mut fake, &mut buf, deadline).unwrap().unwrap();
        assert_eq!(state.kind, internal::STATE);
        std::thread::sleep(Duration::from_millis(600));
        // the late answer goes nowhere: the channel went with the process
        let late = write(&mut fake, &Frame::new(kind::RESULT).str(tag::TEXT, "late"));
        late.is_err() || read_until(&mut fake, &mut buf, Instant::now() + Duration::from_millis(200)).is_err()
    });
    let r = p.forward(&Frame::new(kind::PAGES));
    assert_eq!(r.kind, kind::RESULT);
    assert_eq!(p.restarts, 1, "a new content process");
    // SAFETY: signal 0 only checks that the process exists
    assert_ne!(unsafe { kill(pid, 0) }, 0, "the hung process was killed");
    assert!(t.join().unwrap(), "the late answer reached no one");
}

#[test]
fn a_process_that_hangs_reopening_a_page_is_killed_and_the_page_dropped() {
    let (s, dir) = shared("restore-hang", false, |c| c.hang = Duration::from_millis(300));
    // a content process that never answers; on a busy host it may be
    // killed before its shell has run a line, so it says nothing itself
    let script = dir.0.join("hang.sh");
    std::fs::write(&script, "#!/bin/sh\nexec /bin/sleep 30\n").unwrap();
    std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let mut s = s;
    s.config.isolate = Some(script);
    let mut p = Proxy::new(1, &s);
    let mine = p.new_page().get_num(tag::PAGE).unwrap() as u32;
    p.adopt(vec![page(mine)]);
    let note = p.recover("a test");
    // the status the host waited for after its kill
    assert!(note.contains(&format!("p{mine} could not be opened again (it did not answer")), "{note}");
    assert!(note.contains("and was killed (it was ended by signal 9)"), "the process that hung was killed: {note}");
    assert_eq!(p.restarts, 2, "the hung process was replaced");
    assert!(p.pages.is_empty() && p.lost.contains(&mine));
    assert_eq!(s.pages.load(Ordering::SeqCst), 0, "the dropped page was given back");
    let pid = p.child.as_ref().map(Content::pid).unwrap();
    // SAFETY: signal 0 only checks that the process exists
    assert_eq!(unsafe { kill(pid, 0) }, 0, "the new process is held");
}

#[test]
fn a_session_past_its_share_of_registrations_leaves_room_for_the_others() {
    let (s, _dir) = shared("share", true, |c| c.max_sessions = 16);
    let net = s.net.clone().unwrap();
    let share = net.slot_limit() / 16;
    let (mut one, mut two) = (Proxy::new(1, &s), Proxy::new(2, &s));
    let reg = Frame::new(internal::NET_REGISTER);
    for _ in 0..share {
        assert_eq!(one.answer(&reg).unwrap().kind, kind::RESULT);
    }
    assert_eq!(code_of(&one.answer(&reg).unwrap()), Some(code::TOO_MANY_PAGES), "past its share");
    assert_eq!(two.answer(&reg).unwrap().kind, kind::RESULT, "another session still registers");
    // with one session allowed, its share is the whole limit, which the host holds to
    let (s, _dir) = shared("host-cap", true, |c| c.max_sessions = 1);
    let (mut one, mut two) = (Proxy::new(1, &s), Proxy::new(2, &s));
    let limit = s.net.as_ref().unwrap().slot_limit();
    for _ in 0..limit {
        assert_eq!(one.answer(&reg).unwrap().kind, kind::RESULT);
    }
    assert_eq!(code_of(&two.answer(&reg).unwrap()), Some(code::TOO_MANY_PAGES), "the host is full");
    let t = one.tokens.keys().next().unwrap().clone();
    assert_eq!(one.answer(&Frame::new(internal::NET_RELEASE).bytes(tag::DATA, &t)).unwrap().kind, kind::RESULT);
    assert_eq!(two.answer(&reg).unwrap().kind, kind::RESULT, "a released registration is room again");
}

#[test]
fn a_registration_made_while_the_network_process_is_replaced_is_counted_in_the_new_one() {
    let (mut s, dir) = shared("replaced", false, |_| {});
    let (old_host, mut old) = UnixStream::pair().unwrap();
    let (new_host, mut new) = UnixStream::pair().unwrap();
    let control = Control::new(old_host, Duration::from_secs(5)).unwrap();
    let net = Arc::new(Net::new(&dir.0.join("s.net"), control, None, Some(Process::default())));
    s.net = Some(net.clone());
    let theirs = net.clone();
    // the old process takes the registration and ends before answering;
    // the host's request goes to the process that replaces it
    let service = std::thread::spawn(move || {
        let q = netw::Frame::read_from(&mut old).unwrap().unwrap();
        assert_eq!(q.kind, netw::kind::REGISTER);
        drop(old);
        theirs.replaced(new_host, 0);
        for (want, answer) in [(netw::kind::REGISTER, &b"in-the-new-one!!"[..]), (netw::kind::UNREGISTER, &b""[..])] {
            let q = netw::Frame::read_from(&mut new).unwrap().unwrap();
            assert_eq!(q.kind, want);
            let r = netw::Frame::new(netw::kind::REGISTERED).num(netw::tag::ID, q.get_num(netw::tag::ID).unwrap());
            r.bytes(netw::tag::TOKEN, answer).write_to(&mut new).unwrap();
        }
    });
    let mut p = Proxy::new(1, &s);
    let r = p.answer(&Frame::new(internal::NET_REGISTER)).unwrap();
    assert_eq!(r.kind, kind::RESULT, "{r:?}");
    assert_eq!(net.held(), 1, "the registration the new process holds is counted");
    let t = r.field(tag::DATA).unwrap().to_vec();
    assert_eq!(p.answer(&Frame::new(internal::NET_RELEASE).bytes(tag::DATA, &t)).unwrap().kind, kind::RESULT);
    assert_eq!(net.held(), 0, "and given back once");
    service.join().unwrap();
}

#[test]
fn a_registration_the_replacing_process_makes_with_no_room_left_is_dropped_and_refused() {
    let (mut s, dir) = shared("replaced-full", false, |_| {});
    let (old_host, mut old) = UnixStream::pair().unwrap();
    let (new_host, mut new) = UnixStream::pair().unwrap();
    let control = Control::new(old_host, Duration::from_secs(5)).unwrap();
    let net = Arc::new(Net::new(&dir.0.join("s.net"), control, None, Some(Process::default())));
    s.net = Some(net.clone());
    let theirs = net.clone();
    // the new process's count is full before it answers, so the slot taken
    // in the old one cannot move to it
    let service = std::thread::spawn(move || {
        let q = netw::Frame::read_from(&mut old).unwrap().unwrap();
        assert_eq!(q.kind, netw::kind::REGISTER);
        drop(old);
        theirs.replaced(new_host, 0);
        theirs.fill();
        let mut got = Vec::new();
        for answer in [&b"no-room-for-it!!"[..], &b""[..]] {
            let q = netw::Frame::read_from(&mut new).unwrap().unwrap();
            got.push((q.kind, q.field(netw::tag::TOKEN).map(<[u8]>::to_vec)));
            let r = netw::Frame::new(netw::kind::REGISTERED).num(netw::tag::ID, q.get_num(netw::tag::ID).unwrap());
            r.bytes(netw::tag::TOKEN, answer).write_to(&mut new).unwrap();
        }
        got
    });
    let mut p = Proxy::new(1, &s);
    let r = p.answer(&Frame::new(internal::NET_REGISTER)).unwrap();
    assert_eq!(code_of(&r), Some(code::TOO_MANY_PAGES), "{r:?}");
    assert!(p.tokens.is_empty());
    assert_eq!(net.held(), net.slot_limit() as u64, "the full count is left as it was");
    let got = service.join().unwrap();
    assert_eq!(got[0].0, netw::kind::REGISTER);
    assert_eq!(got[1], (netw::kind::UNREGISTER, Some(b"no-room-for-it!!".to_vec())), "the registration is dropped");
}

#[test]
fn a_registration_asked_between_requests_is_answered_and_a_page_number_refused() {
    let (s, _dir) = shared("idle-ask", true, |_| {});
    let (host, mut fake) = UnixStream::pair().unwrap();
    let sleeper = std::process::Command::new("/bin/sleep").arg("30").spawn().unwrap();
    let mut p = Proxy::new(1, &s);
    p.child = Some(Content::fake(sleeper, host));
    write(&mut fake, &Frame::new(internal::NET_REGISTER)).unwrap();
    write(&mut fake, &Frame::new(internal::NEW_PAGE)).unwrap();
    assert!(p.child_spoke(), "the session goes on");
    let mut buf = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    let reg = read_until(&mut fake, &mut buf, deadline).unwrap().unwrap();
    assert_eq!(reg.kind, kind::RESULT, "{reg:?}");
    assert_eq!(p.tokens.len(), 1, "made in the session's partition and held for it");
    let page = read_until(&mut fake, &mut buf, deadline).unwrap().unwrap();
    assert_eq!(code_of(&page), Some(code::REFUSED), "{page:?}");
    assert_eq!(s.pages.load(Ordering::SeqCst), 0, "no page number given out");
    p.child.take().unwrap().kill();
}

#[test]
fn between_two_requests_a_content_process_gets_a_bounded_number_of_registrations() {
    let (host, mut fake) = UnixStream::pair().unwrap();
    let sleeper = std::process::Command::new("/bin/sleep").arg("30").spawn().unwrap();
    let mut c = Content::fake(sleeper, host);
    let mut answered = 0;
    let mut answer = |_: &Frame| {
        answered += 1;
        Some(Frame::new(kind::RESULT))
    };
    for _ in 0..20 {
        write(&mut fake, &Frame::new(internal::NET_RELEASE)).unwrap();
    }
    assert_eq!(c.idle_read(&mut answer), None);
    let mut buf = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut next = |fake: &mut UnixStream| read_until(fake, &mut buf, deadline).unwrap().unwrap();
    let got: Vec<Option<u64>> = (0..20).map(|_| code_of(&next(&mut fake))).collect();
    assert_eq!(got.iter().filter(|c| c.is_none()).count(), 16, "{got:?}");
    assert!(got[16..].iter().all(|&c| c == Some(code::REFUSED)), "{got:?}");
    // a request starts the count again
    write(&mut fake, &Frame::new(kind::RESULT)).unwrap();
    assert!(c.ask(&Frame::new(kind::PAGES), Duration::from_secs(5), &mut answer).is_ok());
    assert_eq!(next(&mut fake).kind, kind::PAGES);
    write(&mut fake, &Frame::new(internal::NET_REGISTER)).unwrap();
    assert_eq!(c.idle_read(&mut answer), None);
    assert_eq!(next(&mut fake).kind, kind::RESULT);
    drop(answer);
    assert_eq!(answered, 17);
    c.kill();
}
