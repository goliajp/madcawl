//! The wait for a pool slot: in arrival order, bounded in length, ended
//! only by the request's deadline or cancellation, and never reported as
//! a connect timeout, which bounds only the connect of a new socket.

// the fixture's test CA is not needed here: plain HTTP only
#[allow(unused_imports)]
mod common;

use common::{Req, reply, serve};
use madcawl_net::fetch::{Config, Request};
use madcawl_net::pool::{Checkout, Key, Pool, PoolLimits};
use madcawl_net::sock::Cancel;
use madcawl_net::{Client, NetError, Response, Url};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

fn get(c: &Client, url: &str) -> Result<Response, NetError> {
    c.fetch(&Request::get(Url::parse(url).unwrap()))
}

fn one_slot(max_queued: usize) -> Client {
    Client::new(Config { pool: PoolLimits { per_origin: 1, max_queued, ..PoolLimits::default() }, ..Config::default() })
}

/// Holds the server's answers to `/hold` until opened.
#[derive(Default)]
struct Gate {
    open: Mutex<bool>,
    cv: Condvar,
}

impl Gate {
    fn wait(&self) {
        let mut open = self.open.lock().unwrap();
        while !*open {
            open = self.cv.wait(open).unwrap();
        }
    }

    fn open(&self) {
        *self.open.lock().unwrap() = true;
        self.cv.notify_all();
    }
}

fn held(gate: &Arc<Gate>) -> common::Fixture {
    let g = gate.clone();
    serve(Arc::new(move |r: &Req| {
        if r.target == "/hold" {
            g.wait();
        }
        Some(reply(200, &[], r.target.as_bytes()))
    }))
}

fn until(what: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !what() {
        assert!(Instant::now() < end, "the condition never came true");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn fifty_requests_to_one_origin_wait_past_the_connect_timeout_and_all_complete() {
    let (now, peak) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (n, p) = (now.clone(), peak.clone());
    let f = serve(Arc::new(move |_: &Req| {
        p.fetch_max(n.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(100));
        n.fetch_sub(1, Ordering::SeqCst);
        Some(reply(200, &[], b"ok"))
    }));
    assert_eq!(Config::default().connect_timeout, Duration::from_secs(15));
    // nine rounds of six at 100 ms each: the last requests wait ~800 ms for a slot
    let c = Client::new(Config { connect_timeout: Duration::from_millis(300), ..Config::default() });
    let start = Instant::now();
    std::thread::scope(|s| {
        let all: Vec<_> = (0..50).map(|_| s.spawn(|| get(&c, &f.url("/")).map(|r| r.status))).collect();
        for h in all {
            assert_eq!(h.join().unwrap(), Ok(200));
        }
    });
    assert!(start.elapsed() >= Duration::from_millis(400), "the last requests waited past 300 ms: {:?}", start.elapsed());
    assert_eq!(peak.load(Ordering::SeqCst), 6, "six at a time");
    assert_eq!(f.connections(), 6, "each later request reused an idle connection");
}

#[test]
fn waiting_requests_are_served_in_arrival_order() {
    let gate = Arc::new(Gate::default());
    let f = held(&gate);
    let c = one_slot(256);
    std::thread::scope(|s| {
        s.spawn(|| get(&c, &f.url("/hold")).unwrap());
        until(|| f.requests().len() == 1);
        for i in 0..8 {
            let (c, url) = (&c, f.url(&format!("/{i}")));
            s.spawn(move || get(c, &url).unwrap());
            until(|| c.pool().waiting() == i + 1);
        }
        gate.open();
    });
    let order: Vec<_> = f.requests().into_iter().map(|r| r.target).collect();
    assert_eq!(order, ["/hold", "/0", "/1", "/2", "/3", "/4", "/5", "/6", "/7"]);
    assert_eq!(f.connections(), 1);
}

#[test]
fn a_full_queue_refuses_the_next_request() {
    let gate = Arc::new(Gate::default());
    let f = held(&gate);
    let c = one_slot(2);
    std::thread::scope(|s| {
        s.spawn(|| get(&c, &f.url("/hold")).unwrap());
        until(|| f.requests().len() == 1);
        let queued: Vec<_> = (0..2).map(|_| s.spawn(|| get(&c, &f.url("/q")).map(|r| r.status))).collect();
        until(|| c.pool().waiting() == 2);
        let host = format!("{}:{}", f.addr.ip(), f.addr.port());
        let refused = NetError::Refused(format!("2 requests already wait for a connection to {host}"));
        assert_eq!(get(&c, &f.url("/over")), Err(refused));
        gate.open();
        for h in queued {
            assert_eq!(h.join().unwrap(), Ok(200));
        }
    });
    assert_eq!(c.pool().waiting(), 0);
}

#[test]
fn a_waiting_request_ends_on_cancel_and_at_its_deadline() {
    let gate = Arc::new(Gate::default());
    let f = held(&gate);
    let c = one_slot(256);
    let cancel = Cancel::new();
    let mut req = Request::get(Url::parse(&f.url("/c")).unwrap());
    req.cancel = Some(cancel.clone());
    std::thread::scope(|s| {
        s.spawn(|| get(&c, &f.url("/hold")).unwrap());
        until(|| f.requests().len() == 1);
        let waiter = s.spawn(|| c.fetch(&req).map(|r| r.status));
        until(|| c.pool().waiting() == 1);
        cancel.cancel();
        assert_eq!(waiter.join().unwrap(), Err(NetError::Cancelled));
        assert_eq!(c.pool().waiting(), 0);
        gate.open();
    });
    let pool = Pool::new(PoolLimits { per_origin: 1, ..PoolLimits::default() });
    let key = Key { tls: false, host: "example.test".into(), port: 80 };
    let far = Instant::now() + Duration::from_secs(300);
    let Ok(Checkout::Slot(_slot, idle)) = pool.checkout(&key, far, None, false) else { panic!("a slot") };
    assert!(idle.is_none());
    let start = Instant::now();
    assert!(matches!(pool.checkout(&key, start + Duration::from_millis(300), None, false), Err(NetError::Deadline)));
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(290) && took < Duration::from_secs(5), "{took:?}");
    assert_eq!(pool.waiting(), 0);
}

#[test]
fn past_the_total_cap_the_oldest_idle_connection_closes_and_with_none_idle_a_request_waits() {
    let gate = Arc::new(Gate::default());
    let (a, b, d) = (held(&gate), held(&gate), held(&gate));
    let limits = PoolLimits { max_total: 2, ..PoolLimits::default() };
    let c = Client::new(Config { pool: limits, ..Config::default() });
    get(&c, &a.url("/")).unwrap();
    get(&c, &b.url("/")).unwrap();
    assert_eq!((c.pool().total(), c.pool().idle_count()), (2, 2));
    // a third origin: a's idle connection, the oldest, makes room
    get(&c, &d.url("/")).unwrap();
    assert_eq!(c.pool().total(), 2);
    get(&c, &b.url("/")).unwrap();
    assert_eq!(b.connections(), 1, "b's connection stayed");
    get(&c, &a.url("/")).unwrap();
    assert_eq!(a.connections(), 2, "a's was closed");
    std::thread::scope(|s| {
        let held_a = s.spawn(|| get(&c, &a.url("/hold")).unwrap());
        let held_b = s.spawn(|| get(&c, &b.url("/hold")).unwrap());
        until(|| a.requests().len() == 3 && b.requests().len() == 3);
        // both connections in use: d waits for one of them to be done
        let waiter = s.spawn(|| get(&c, &d.url("/after")).map(|r| r.body));
        until(|| c.pool().waiting() == 1);
        assert_eq!(c.pool().total(), 2);
        gate.open();
        assert_eq!(waiter.join().unwrap().unwrap(), b"/after");
        held_a.join().unwrap();
        held_b.join().unwrap();
    });
    assert!(c.pool().total() <= 2);
}

// macOS only: there 127.0.0.2 is not configured on lo0 unless someone added
// the alias, so a connect to it waits without an answer and no packet leaves
// the machine; Linux answers the whole 127/8 on lo and refuses at once
#[cfg(target_os = "macos")]
#[test]
fn the_connect_timeout_still_bounds_the_connect_of_a_new_socket() {
    let c = Client::new(Config { connect_timeout: Duration::from_millis(500), ..Config::default() });
    let start = Instant::now();
    assert_eq!(get(&c, "http://127.0.0.2:9/"), Err(NetError::ConnectTimeout));
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(450) && took < Duration::from_secs(5), "{took:?}");
}

// macOS only, as above: the first connection to an origin is opened alone
// and the requests after it wait for it; when it fails they open their
// own at once rather than one after another
#[cfg(target_os = "macos")]
#[test]
fn when_the_first_connection_fails_the_waiting_requests_open_theirs_together() {
    let c = Client::new(Config { connect_timeout: Duration::from_millis(500), ..Config::default() });
    let start = Instant::now();
    std::thread::scope(|s| {
        let all: Vec<_> = (0..4).map(|_| s.spawn(|| get(&c, "https://127.0.0.2:9/"))).collect();
        for h in all {
            assert_eq!(h.join().unwrap(), Err(NetError::ConnectTimeout));
        }
    });
    let took = start.elapsed();
    assert!(took < Duration::from_millis(1500), "two connect timeouts, not four: {took:?}");
}
