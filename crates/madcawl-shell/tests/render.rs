//! `render`: a page painted whole, trimmed, with the boxes of its links and images, and the command
//! writing all three files or none.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

mod faces;

use madcawl_shell::limits::{EXIT_CPU, EXIT_MEMORY};
use madcawl_shell::render::{self, Options, Rendered};

const PAGE: &str = "<body style='margin:30px'>\
    <img src='pic.png' alt='a \"pic\"' width=50 height=40 style='display:block;background:#000'>\
    <p style='width:120px;margin:10px 0 0;font:16px/20px sans-serif'>text \
    <a href='https://x.test/l?a=1&amp;b=2'>a link that wraps over several lines</a> end</p>";

fn options(width: f32, scale: f32) -> Options {
    Options {
        path: "-".into(),
        out: "unused".into(),
        width,
        scale,
        charset: None,
        max_mem: None,
        max_cpu: None,
        faces: faces::faces(),
        resources: Vec::new(),
    }
}

fn rendered(html: &str, scale: f32) -> Rendered {
    render::render(html.as_bytes(), None, &options(400.0, scale), Vec::new()).expect("renders")
}

#[test]
fn boxes_are_per_line_and_shifted_by_the_trim() {
    for scale in [1.0, 2.0] {
        let r = rendered(PAGE, scale);
        let rep = &r.report;
        assert_eq!(
            rep.offset,
            (22.0, 22.0),
            "the ink starts at 30, the margin is 8"
        );
        let img: Vec<_> = rep.boxes.iter().filter(|b| b.tag == "img").collect();
        assert_eq!(img.len(), 1);
        assert_eq!(
            (img[0].x, img[0].y, img[0].w, img[0].h),
            (8.0, 8.0, 50.0, 40.0)
        );
        assert_eq!(img[0].url.as_deref(), Some("pic.png"));
        assert_eq!(img[0].alt.as_deref(), Some("a \"pic\""));
        let links: Vec<_> = rep.boxes.iter().filter(|b| b.tag == "a").collect();
        assert!(links.len() >= 3, "one box per line: {links:?}");
        for w in links.windows(2) {
            assert!(w[1].y > w[0].y, "each on a line below the last: {links:?}");
        }
        for l in &links {
            assert_eq!(l.url.as_deref(), Some("https://x.test/l?a=1&b=2"));
            assert!(l.x >= 8.0 && l.x + l.w <= 8.0 + 120.0 + 0.01, "{l:?}");
            assert!(l.y > 8.0 + 40.0 && l.h > 0.0);
        }
        assert!(!rep.cut);
        assert!(
            rep.width <= 120.0 + 16.0 + 0.01,
            "trimmed to the 120px paragraph: {}",
            rep.width
        );
        assert!(r.json.contains("\"href\": \"https://x.test/l?a=1&b=2\""));
        assert!(r.json.contains("\"alt\": \"a \\\"pic\\\"\""));
    }
}

#[test]
fn a_page_taller_than_a_bitmap_is_cut() {
    let html = "<body style='margin:0'><div style='height:40000px;background:#123'></div>";
    let r = rendered(html, 2.0);
    assert!(r.report.cut);
    assert_eq!(r.report.page_height, 40000.0);
    assert!(r.json.contains("\"cut\": true"));
}

#[test]
fn a_page_ending_inside_a_device_row_is_trimmed_at_the_bottom() {
    // 30 + 20.3 + 30 = 80.3 px tall, 160.6 device rows at scale 2
    let html =
        "<body style='margin:30px'><div style='width:50px;height:20.3px;background:#000'></div>";
    let r = rendered(html, 2.0);
    assert_eq!(r.report.offset, (22.0, 22.0));
    assert!(
        r.report.height < 40.0,
        "the blank below the box is trimmed: {}",
        r.report.height
    );
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("madcawl-render-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

fn run(stdin: Vec<u8>, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_madcawl-shell"))
        .arg("render")
        .args(args)
        .args(faces::args())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the command starts");
    let mut pipe = c.stdin.take().expect("stdin");
    // the child may stop reading when it reaches a limit
    let feed = std::thread::spawn(move || {
        let _ = pipe.write_all(&stdin);
    });
    let out = c.wait_with_output().expect("the command runs");
    feed.join().expect("the feeding thread");
    out
}

fn listing(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .expect("the directory")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    v.sort();
    v
}

#[test]
fn command_writes_png_webp_and_json() {
    let dir = scratch("ok");
    let prefix = dir.join("page");
    let p = prefix.to_str().unwrap();
    let out = run(
        PAGE.into(),
        &[
            "-",
            "-o",
            p,
            "--width",
            "600",
            "--scale",
            "2",
            "--max-mem",
            "512",
            "--max-cpu",
            "60",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(listing(&dir), ["page.json", "page.png", "page.webp"]);
    let png = std::fs::read(dir.join("page.png")).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let webp = std::fs::read(dir.join("page.webp")).unwrap();
    assert_eq!((&webp[..4], &webp[8..16]), (&b"RIFF"[..], &b"WEBPVP8L"[..]));
    let json = std::fs::read_to_string(dir.join("page.json")).unwrap();
    assert!(json.contains("\"viewport_width\": 600"), "{json}");
    assert!(
        json.contains("{\"tag\": \"img\", \"x\": 8, \"y\": 8, \"w\": 50, \"h\": 40"),
        "{json}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bad_arguments_are_usage_errors() {
    let dir = scratch("usage");
    let p = dir.join("x");
    let p = p.to_str().unwrap();
    for args in [
        &["-", "-o", p, "--width", "200"][..],
        &["-", "-o", p, "--width", "1601"],
        &["-", "-o", p, "--scale", "3"],
        &["-", "-o", p, "--max-mem", "0"],
        &["-", "-o", p, "--max-mem", "1048577"],
        &["-", "-o", p, "--max-cpu", "0"],
        &["-", "-o", p, "--max-cpu", "86401"],
        &["-"],
    ] {
        let out = run(PAGE.into(), args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
    assert!(listing(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_memory_limit_exits_with_its_code_and_writes_nothing() {
    let dir = scratch("mem");
    let p = dir.join("page");
    // the bitmap alone is 1600 by about 4000 device pixels
    let html = "<body style='margin:0'><div style='height:2000px;background:#123'></div>";
    let out = run(
        html.into(),
        &[
            "-",
            "-o",
            p.to_str().unwrap(),
            "--width",
            "800",
            "--max-mem",
            "4",
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(EXIT_MEMORY as i32),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("memory limit"));
    assert!(listing(&dir).is_empty(), "{:?}", listing(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

// a page that takes seconds of CPU time to lay out at width 320
fn long_page() -> String {
    let mut html = String::from("<body>");
    while html.len() < 24 << 20 {
        html.push_str("<p>some words <b>to lay</b> out <a href=#x>in lines</a> of text</p>\n");
    }
    html
}

#[test]
fn the_cpu_limit_exits_with_its_code_and_writes_nothing() {
    let dir = scratch("cpu");
    let p = dir.join("page");
    let html = long_page();
    let out = run(
        html.into_bytes(),
        &[
            "-",
            "-o",
            p.to_str().unwrap(),
            "--width",
            "320",
            "--max-cpu",
            "1",
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(EXIT_CPU as i32),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("CPU time limit"));
    assert!(listing(&dir).is_empty(), "{:?}", listing(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

// what an outer bound such as a container's memory cap does: SIGKILL, with no chance to clean up
#[test]
fn a_process_killed_outright_leaves_no_output_under_its_names() {
    let dir = scratch("killed");
    let p = dir.join("page");
    let mut c = Command::new(env!("CARGO_BIN_EXE_madcawl-shell"))
        .args(["render", "-", "-o", p.to_str().unwrap(), "--width", "320"])
        .args(faces::args())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the command starts");
    let mut pipe = c.stdin.take().expect("stdin");
    pipe.write_all(long_page().as_bytes()).expect("the page is fed");
    drop(pipe);
    std::thread::sleep(std::time::Duration::from_millis(300));
    c.kill().expect("the kill is sent");
    let status = c.wait().expect("the command ends");
    assert!(!status.success());
    let left = listing(&dir);
    assert!(
        left.iter().all(|n| n.ends_with(".tmp")),
        "only temporary files may remain: {left:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
