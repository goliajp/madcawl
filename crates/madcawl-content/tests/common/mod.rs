//! What the network tests share: a small site on 127.0.0.1 whose routes
//! each test file gives, and agent sessions on a host in this process or
//! in the executable.
#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use madcawl_mcp::json::{self, Value};
use madcawl_shell::serve::{Config, Server};

pub const JS: &str = "Content-Type: text/javascript\r\n";

pub fn respond(s: &mut TcpStream, status: &str, extra: &str, body: &[u8]) {
    let head = format!("HTTP/1.1 {status}\r\nConnection: close\r\n{extra}Content-Length: {}\r\n\r\n", body.len());
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
}

/// A route: answers the request for a lowercased path, given the
/// request's `Cookie` header; whether it knew the path.
pub type Route = fn(&mut TcpStream, &str, &str) -> bool;

fn handle(mut s: TcpStream, route: Route) {
    let mut buf = Vec::new();
    let mut b = [0u8; 4096];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        match s.read(&mut b) {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&b[..n]),
        }
    }
    let req = String::from_utf8_lossy(&buf).to_ascii_lowercase();
    let path = req.split_whitespace().nth(1).unwrap_or("").to_owned();
    let cookie = req.lines().find_map(|l| l.strip_prefix("cookie:")).unwrap_or("").to_owned();
    if !route(&mut s, &path, &cookie) {
        respond(&mut s, "404 Not Found", JS, b"log('a 404 body ran')");
    }
}

/// A site on 127.0.0.1 answering with `route`; its origin.
pub fn site(route: Route) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || handle(s, route));
        }
    });
    format!("http://{addr}")
}

pub struct Host {
    pub dir: PathBuf,
    pub mcp: madcawl_mcp::server::Server,
}

impl Host {
    pub fn start() -> Host {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("mcc-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        madcawl_shell::serve::scripts::set_scripts(madcawl_content::open);
        let mut config = Config::new(dir.join("s"));
        config.allow = vec![dir.clone()];
        config.net = true;
        let server = Server::bind(config.clone()).unwrap();
        std::thread::spawn(move || server.run());
        let mcp = madcawl_mcp::server::Server::new(config.socket.clone(), dir.clone());
        Host { dir, mcp }
    }

    /// The reply's text, and whether it is an error.
    pub fn call_any(&mut self, tool: &str, args: &str) -> (String, bool) {
        let line = format!(r#"{{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{{"name":"{tool}","arguments":{args}}}}}"#);
        let v = self.mcp.handle(&line).unwrap();
        let r = v.get("result").unwrap();
        let Some(Value::Arr(c)) = r.get("content") else { panic!("{}", v.to_json()) };
        (c[0].str_at("text").unwrap().to_owned(), r.bool_at("isError").unwrap())
    }

    pub fn call(&mut self, tool: &str, args: &str) -> String {
        let (text, error) = self.call_any(tool, args);
        assert!(!error, "{tool} {args}: {text}");
        text
    }
}

/// A host process, ended when the test ends, a failed one too.
pub struct Child(std::process::Child);

impl Child {
    /// Its content processes' ids, a line each.
    pub fn content_pids(&self) -> String {
        let out = std::process::Command::new("pgrep").args(["-P", &self.0.id().to_string(), "-f", "--", "--content"]).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The executable, listening on a socket in `dir`, and an agent session
/// on it.
pub fn executable(dir: &std::path::Path, extra: &[&str]) -> (Child, Host) {
    executable_to(dir, extra, std::process::Stdio::inherit())
}

/// [`executable`], its standard error and its content processes' going
/// to `stderr`.
pub fn executable_to(dir: &std::path::Path, extra: &[&str], stderr: std::process::Stdio) -> (Child, Host) {
    std::fs::create_dir_all(dir).unwrap();
    let sock = dir.join("s");
    let child = Child(
        std::process::Command::new(env!("CARGO_BIN_EXE_madcawl-content"))
            .args(["--serve", sock.to_str().unwrap(), "--net", "--exit-idle", "30"])
            .args(extra)
            .stderr(stderr)
            .spawn()
            .unwrap(),
    );
    let t0 = Instant::now();
    while !sock.exists() {
        assert!(t0.elapsed() < Duration::from_secs(10), "the host never listened");
        std::thread::sleep(Duration::from_millis(20));
    }
    (child, Host { dir: dir.to_owned(), mcp: madcawl_mcp::server::Server::new(sock, dir.to_owned()) })
}

pub fn open_at(h: &mut Host, url: &str) -> (String, bool) {
    h.call_any("open", &format!("{{\"path\":{}}}", json::s(url).to_json()))
}

#[repr(C)]
struct RusageInfoV0 {
    uuid: [u8; 16],
    user_time: u64,
    system_time: u64,
    pkg_idle_wkups: u64,
    interrupt_wkups: u64,
    rest: [u64; 6],
}

#[repr(C)]
struct Timebase {
    numer: u32,
    denom: u32,
}

unsafe extern "C" {
    fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut RusageInfoV0) -> i32;
    fn mach_timebase_info(info: *mut Timebase) -> i32;
}

/// The CPU time process `pid` has used, and how many times it woke.
pub fn usage(pid: i32) -> (Duration, u64) {
    let mut u = RusageInfoV0 { uuid: [0; 16], user_time: 0, system_time: 0, pkg_idle_wkups: 0, interrupt_wkups: 0, rest: [0; 6] };
    let mut tb = Timebase { numer: 0, denom: 0 };
    // SAFETY: a buffer of the v0 flavor's layout, and a timebase struct
    let (r, t) = unsafe { (proc_pid_rusage(pid, 0, &mut u), mach_timebase_info(&mut tb)) };
    assert!(r == 0 && t == 0, "the usage of {pid}");
    let ticks = (u.user_time + u.system_time) as u128;
    let ns = ticks * tb.numer as u128 / tb.denom as u128;
    (Duration::from_nanos(ns as u64), u.pkg_idle_wkups + u.interrupt_wkups)
}
