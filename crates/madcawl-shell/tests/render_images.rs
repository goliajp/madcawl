//! `render` drawing images: a `data:` PNG and a GIF a `--resource` maps a `cid:` URL to, written here by
//! hand from known pixels, give exactly those pixels in the output; an image that does not decode keeps
//! its placeholder, and the JSON says which decoded.

mod faces;

use madcawl_shell::render::{self, Options, parse_args};

fn options(scale: f32, resources: Vec<(String, std::path::PathBuf)>) -> Options {
    Options {
        path: "-".into(),
        out: "unused".into(),
        width: 400.0,
        scale,
        charset: None,
        max_mem: None,
        max_cpu: None,
        faces: faces::faces(),
        resources,
    }
}

fn crc32(b: &[u8]) -> u32 {
    let mut c = !0u32;
    for &v in b {
        c ^= u32::from(v);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend(data);
    out.extend(&body);
    out.extend(crc32(&body).to_be_bytes());
}

// an RGBA PNG of `rows`, its zlib stream one stored block
fn png(w: u32, rows: &[Vec<[u8; 4]>]) -> Vec<u8> {
    let mut raw = Vec::new();
    for r in rows {
        raw.push(0);
        raw.extend(r.iter().flatten());
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &raw {
        a = (a + u32::from(v)) % 65521;
        b = (b + a) % 65521;
    }
    let mut z = vec![0x78, 0x01, 0x01];
    let n = raw.len() as u16;
    z.extend(n.to_le_bytes());
    z.extend((!n).to_le_bytes());
    z.extend(&raw);
    z.extend((b << 16 | a).to_be_bytes());
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend((rows.len() as u32).to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

// a 2x1 GIF, red then blue: LZW codes clear, 0, 1, end, three bits each
const GIF: &[u8] = &[
    b'G', b'I', b'F', b'8', b'9', b'a', 2, 0, 1, 0, 0x80, 0, 0, 255, 0, 0, 0, 0, 255, 0x2c, 0, 0,
    0, 0, 2, 0, 1, 0, 0, 2, 2, 0x44, 0x0a, 0, 0x3b,
];

fn base64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let v = c
            .iter()
            .enumerate()
            .fold(0u32, |v, (i, &x)| v | u32::from(x) << (16 - 8 * i));
        for i in 0..4 {
            s.push(if i <= c.len() {
                A[(v >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const HALF_BLACK: [u8; 4] = [0, 0, 0, 128];

// the pixel at device (x, y) of a rendered PNG, as (r, g, b, a)
fn pixel(png: &[u8], x: u32, y: u32) -> [u8; 4] {
    let img =
        madcawl_image::decode(png, madcawl_image::Limits::default()).expect("the output decodes");
    let i = ((y * img.width + x) * 4) as usize;
    let [b, g, r, a] = [
        img.data[i],
        img.data[i + 1],
        img.data[i + 2],
        img.data[i + 3],
    ];
    [r, g, b, a]
}

#[test]
fn a_data_png_and_a_cid_gif_draw_their_pixels() {
    let dir = std::env::temp_dir().join(format!("madcawl-render-images-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let gif = dir.join("part1.gif");
    std::fs::write(&gif, GIF).unwrap();
    let data = base64(&png(2, &[vec![RED, GREEN], vec![BLUE, HALF_BLACK]]));
    let html = format!(
        "<body style='margin:20px'><img src=' data:image/png;base64,{data} '>\
         <img src='cid:part1@x' style='width:4px;height:2px'>\
         <img src='data:image/png;base64,AAAA' alt=''></body>"
    );
    for scale in [1u32, 2] {
        let o = options(scale as f32, vec![("cid:part1@x".into(), gif.clone())]);
        let r = render::render(html.as_bytes(), None, &o, Vec::new()).expect("renders");
        let m = 8 * scale;
        let at = |x: u32, y: u32| pixel(&r.png, m + x * scale, m + y * scale);
        assert_eq!(at(0, 0), RED);
        assert_eq!(at(1, 0), GREEN);
        assert_eq!(at(0, 1), BLUE);
        // half-transparent black over the white page
        assert_eq!(at(1, 1), [127, 127, 127, 255]);
        // the GIF's two pixels, each stretched over two by two CSS px
        for (x, y, c) in [(2, 0, RED), (3, 1, RED), (4, 0, BLUE), (5, 1, BLUE)] {
            assert_eq!(at(x, y), c, "({x}, {y}) at scale {scale}");
        }
        let imgs: Vec<_> = r.report.boxes.iter().filter(|b| b.tag == "img").collect();
        assert_eq!(imgs.len(), 3);
        assert_eq!(imgs[0].natural, Some((2, 2)));
        assert_eq!(
            (imgs[1].natural, imgs[1].w, imgs[1].h),
            (Some((2, 1)), 4.0, 2.0)
        );
        assert_eq!(imgs[2].natural, None);
        assert!(
            r.json
                .contains("\"decoded\": true, \"natural_width\": 2, \"natural_height\": 1}"),
            "{}",
            r.json
        );
        assert!(r.json.contains("\"decoded\": false}"), "{}", r.json);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_image_that_does_not_load_keeps_the_placeholder() {
    // a broken image of a given size, and the same size with an image that does not decode or resolve
    let base = "<body style='margin:20px'><img style='width:30px;height:20px'";
    let none = render::render(
        format!("{base}>").as_bytes(),
        None,
        &options(1.0, Vec::new()),
        Vec::new(),
    )
    .unwrap();
    for src in [
        "data:image/png;base64,AAAA",
        "cid:missing",
        "data:,notanimage",
    ] {
        let html = format!("{base} src='{src}'>");
        let r =
            render::render(html.as_bytes(), None, &options(1.0, Vec::new()), Vec::new()).unwrap();
        assert_eq!(r.png, none.png, "{src}");
    }
}

#[test]
fn resource_options_are_parsed() {
    let faces = faces::args();
    let with = |extra: &[&'static str]| {
        let mut args = vec!["-", "-o", "x"];
        args.extend(extra);
        args.extend(faces.iter().map(String::as_str));
        parse_args(&args)
    };
    let o = with(&["--resource", "cid:a=b@c", "/tmp/f=1.gif"]).expect("parses");
    assert_eq!(
        o.resources,
        [("cid:a=b@c".to_owned(), "/tmp/f=1.gif".into())]
    );
    for bad in [
        &["--resource", "", "/tmp/f"][..],
        &["--resource", "cid:a", ""],
        &["--resource", "cid:a"],
    ] {
        assert!(with(bad).is_none(), "{bad:?}");
    }
}

// a page in `dir/page` drawing `src` as a 30x20 image, rendered from its file
fn page_image(dir: &std::path::Path, src: &str) -> Vec<u8> {
    let html =
        format!("<body style='margin:20px'><img src='{src}' style='width:30px;height:20px'>");
    render::render(
        html.as_bytes(),
        Some(&dir.join("page")),
        &options(1.0, Vec::new()),
        Vec::new(),
    )
    .expect("renders")
    .png
}

#[test]
fn a_page_reads_images_only_from_below_its_directory_and_only_regular_files() {
    let dir = std::env::temp_dir().join(format!("madcawl-render-beside-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("page/sub")).unwrap();
    std::fs::write(dir.join("page/sub/in.gif"), GIF).unwrap();
    std::fs::write(dir.join("out.gif"), GIF).unwrap();
    std::os::unix::fs::symlink(dir.join("out.gif"), dir.join("page/link.gif")).unwrap();
    std::os::unix::fs::symlink(dir.join("page/sub/in.gif"), dir.join("page/inner.gif")).unwrap();
    let fifo = dir.join("page/fifo.gif");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(made.success());
    let none = page_image(&dir, "missing.gif");
    let loaded = page_image(&dir, "sub/in.gif");
    assert_ne!(loaded, none, "an image below the page's directory is drawn");
    assert_eq!(
        page_image(&dir, "inner.gif"),
        loaded,
        "a link that stays below it too"
    );
    assert_eq!(page_image(&dir, "./sub/../sub/in.gif?x#y"), loaded);
    // the open does not wait for a writer, and what is not a regular file is not read
    for src in [
        "../out.gif",
        "sub/../../out.gif",
        "link.gif",
        "fifo.gif",
        "sub",
        "/etc/passwd",
    ] {
        assert_eq!(page_image(&dir, src), none, "{src}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_resource_that_is_not_a_regular_file_is_not_read() {
    let dir = std::env::temp_dir().join(format!("madcawl-render-fifo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fifo = dir.join("f.gif");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let html = "<body style='margin:20px'><img src='cid:f' style='width:30px;height:20px'>";
    let none =
        render::render(html.as_bytes(), None, &options(1.0, Vec::new()), Vec::new()).unwrap();
    let o = options(1.0, vec![("cid:f".into(), fifo)]);
    let r = render::render(html.as_bytes(), None, &o, Vec::new()).unwrap();
    assert_eq!(r.png, none.png);
    let _ = std::fs::remove_dir_all(&dir);
}
