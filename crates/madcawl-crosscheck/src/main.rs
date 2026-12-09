//! `madcawl-crosscheck`: the same pages painted by two builds of this tool, one over madcawl's own faces
//! and raster (built with the `own` feature) and one over CoreText and CoreGraphics, and judged by the
//! rules of [`madcawl_crosscheck::judge`].
//!
//!     madcawl-crosscheck dump [OPTIONS]
//!         page paths on stdin, a line each; each page's dump on stdout as soon as it is made
//!     madcawl-crosscheck digest [OPTIONS]
//!         page paths on stdin; each page's dump as a line of hashes (bitmap size, boxes, glyphs, bitmap,
//!         text coverage, ink and non-text boxes), to compare the same build's pages across machines; the
//!         pages are dumped in this process, so a page that crashes it ends the batch
//!     madcawl-crosscheck compare --own <build> --reference <build> [--keep <dir>] [OPTIONS]
//!         page paths on stdin; both builds started as `dump` with the same options, each page asked of
//!         both and judged: a line a page on stdout (path, A, B, C, where comparing stopped (fragment
//!         index, top in CSS px, why), and what failed first in each layer), then the tally (see `summary`)
//!     madcawl-crosscheck glyphs [OPTIONS]
//!         page paths on stdin; each paragraph of each page as this build shapes it: its text, and its
//!         glyphs as face and glyph id, to see why the two builds' glyphs differ
//!     madcawl-crosscheck summary <file>...
//!         the tallies of `compare` outputs added up: pages by layer and status, and the p50, p90, p99
//!         and p99.9 of C's coverage ratios
//!
//! OPTIONS: `--root <dir>` (stylesheet paths from `/` are read below it), `--font <file>` (added to both
//! sides' faces; repeatable), `--fonts <dir>` (`dump`, `digest` and `glyphs` of the own build only: its
//! faces are the font files below the directory instead of the system's; required where the system has
//! no font directories; `compare` does not take it, as CoreText reads the system's faces),
//! `--scale <n>` (device pixels per CSS px, 1), `--viewport <w>x<h>` (CSS
//! px, 800x600, as WPT reference tests are drawn), `--full` (lay out in the viewport but paint and compare
//! the whole page height, up to the largest bitmap drawn). `compare` also takes `--ratio <share>` and
//! `--floor <coverage>`, C's limits (0.08 and 64), `--page-timeout <s>` (60), after which a build is
//! stopped and the page counts as an error, and `--keep <dir>`, where it writes, for every page that
//! fails B or C, both bitmaps (PPM) and text images (PGM). `compare` checks that `--own` is the own build
//! and `--reference` the CoreText one, and stops when a build fails on its first page.
//!
//! A build that crashes on a page, or takes too long, is started again; the page counts as an error.
//! `compare` runs on macOS only; elsewhere there is only the own build.

use std::io::{BufRead, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use madcawl_crosscheck::digest;
use madcawl_crosscheck::dump::{Dumper, OWN, Setup, system};
use madcawl_crosscheck::judge::{Lines, Status, judge};
use madcawl_crosscheck::stats::Tally;
use madcawl_crosscheck::wire::{Head, write_head, write_page};

mod build;
mod files;
use build::Build;
use files::{pgm, ppm, summary};

// seconds a build may take over a page before it is stopped
const PAGE_TIMEOUT: u64 = 60;

struct Opts {
    setup: Setup,
    fonts: Vec<PathBuf>,
    fonts_dir: Option<PathBuf>,
    // the options as given, for the builds `compare` starts
    pass: Vec<String>,
    own: Option<PathBuf>,
    reference: Option<PathBuf>,
    keep: Option<PathBuf>,
    lines: Lines,
    timeout: Duration,
}

fn opts(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        setup: Setup {
            viewport: (800.0, 600.0),
            scale: 1.0,
            root: None,
            full: false,
        },
        fonts: Vec::new(),
        fonts_dir: None,
        pass: Vec::new(),
        own: None,
        reference: None,
        keep: None,
        lines: Lines::default(),
        timeout: Duration::from_secs(PAGE_TIMEOUT),
    };
    let mut it = args.iter();
    while let Some(k) = it.next() {
        if k == "--full" {
            o.setup.full = true;
            o.pass.push(k.clone());
            continue;
        }
        let v = it.next().ok_or_else(|| format!("{k} wants a value"))?;
        match k.as_str() {
            "--root" => o.setup.root = Some(PathBuf::from(v)),
            "--font" => o.fonts.push(PathBuf::from(v)),
            "--fonts" if o.fonts_dir.is_some() => return Err("--fonts is given once".to_owned()),
            "--fonts" => o.fonts_dir = Some(PathBuf::from(v)),
            "--scale" => o.setup.scale = v.parse().map_err(|_| format!("--scale {v}"))?,
            "--viewport" => {
                let (w, h) = v.split_once('x').ok_or_else(|| format!("--viewport {v}"))?;
                let n = |s: &str| s.parse::<f32>().map_err(|_| format!("--viewport {v}"));
                o.setup.viewport = (n(w)?, n(h)?);
            }
            "--own" => o.own = Some(PathBuf::from(v)),
            "--reference" => o.reference = Some(PathBuf::from(v)),
            "--keep" => o.keep = Some(PathBuf::from(v)),
            "--ratio" => o.lines.ratio = v.parse().map_err(|_| format!("--ratio {v}"))?,
            "--floor" => o.lines.floor = v.parse().map_err(|_| format!("--floor {v}"))?,
            "--page-timeout" => {
                let secs: u64 = v.parse().map_err(|_| format!("--page-timeout {v}"))?;
                o.timeout = Duration::from_secs(secs.max(1));
            }
            _ => return Err(format!("unknown option {k}")),
        }
        if !matches!(
            k.as_str(),
            "--own" | "--reference" | "--keep" | "--ratio" | "--floor" | "--page-timeout"
        ) {
            o.pass.extend([k.clone(), v.clone()]);
        }
    }
    Ok(o)
}

fn glyphs(o: Opts) -> Result<(), String> {
    let mut d = Dumper::new(o.setup, &o.fonts, o.fonts_dir.as_deref())?;
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        println!("{line}");
        for p in d.glyphs(Path::new(line.trim_end()))? {
            println!("\t{p}");
        }
    }
    Ok(())
}

fn dump(o: Opts) -> Result<(), String> {
    let mut d = Dumper::new(o.setup, &o.fonts, o.fonts_dir.as_deref())?;
    let out = std::io::stdout();
    let mut out = BufWriter::new(out.lock());
    let head = Head {
        own: OWN,
        system: system(),
    };
    write_head(&head, &mut out).map_err(|e| e.to_string())?;
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let page = d.page(Path::new(line.trim_end()));
        write_page(&page, &mut out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn digests(o: Opts) -> Result<(), String> {
    let mut d = Dumper::new(o.setup, &o.fonts, o.fonts_dir.as_deref())?;
    let out = std::io::stdout();
    let mut out = out.lock();
    writeln!(out, "#system\t{}\t{}", system(), kind(OWN)).map_err(|e| e.to_string())?;
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let path = line.trim_end();
        let page = d.page(Path::new(path));
        writeln!(out, "{}", digest::line(path, &page)).map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n'], " ")
}

fn compare(o: Opts) -> Result<(), String> {
    if o.fonts_dir.is_some() {
        return Err(
            "--fonts is not taken by compare: CoreText reads the system's faces".to_owned(),
        );
    }
    let own_bin = o.own.as_deref().ok_or("--own is needed")?;
    let ref_bin = o.reference.as_deref().ok_or("--reference is needed")?;
    let mut own = Build::start(own_bin, &o.pass, o.timeout)?;
    let mut reference = Build::start(ref_bin, &o.pass, o.timeout)?;
    if !own.head.own || reference.head.own {
        return Err(format!(
            "{} must be the own build and {} the CoreText one; they are {} and {}",
            own_bin.display(),
            ref_bin.display(),
            kind(own.head.own),
            kind(reference.head.own)
        ));
    }
    if own.head.system != reference.head.system {
        return Err("the two builds report different systems".to_owned());
    }
    let lines = o.lines;
    let large_from = (lines.floor as f64 / lines.ratio) as u64;
    let mut tally = Tally::default();
    let out = std::io::stdout();
    let mut out = out.lock();
    for (n, line) in std::io::stdin().lock().lines().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        let path = line.trim_end();
        own.ask(path);
        reference.ask(path);
        let (po, pr) = (own.answer()?, reference.answer()?);
        if let Some(e) = po.error.as_ref().or(pr.error.as_ref()) {
            tally.errors += 1;
            writeln!(out, "{path}\terror\terror\terror\t-\t{}", clean(e))
                .map_err(|e| e.to_string())?;
            continue;
        }
        let v = judge(&po, &pr, &lines);
        tally.add(&v, large_from);
        let cut = match &v.cut {
            None => "-".to_owned(),
            Some(c) if c.excluded.is_some() => {
                format!(
                    "excluded@{} y {}{}: {}",
                    c.index,
                    c.y,
                    if c.alt { " (alternative text)" } else { "" },
                    c.excluded.as_deref().unwrap_or("")
                )
            }
            Some(c) if c.breaks => format!("breaks@{} y {}", c.index, c.y),
            Some(c) => format!("structure@{} y {}", c.index, c.y),
        };
        let marks = [
            (v.held_right, " [holder right edge left out]"),
            (v.held_bottom, " [holder bottom edge left out]"),
            (v.beside_cut, " [edges below the cut left out]"),
            (v.raised_rows, " [rows raised]"),
        ];
        let cut = marks.iter().filter(|m| m.0).fold(cut, |c, m| c + m.1);
        writeln!(
            out,
            "{path}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            v.a.status.word(),
            v.b.status.word(),
            v.c.status.word(),
            clean(&cut),
            clean(&v.a.why),
            clean(&v.b.why),
            clean(&v.c.why)
        )
        .map_err(|e| e.to_string())?;
        if let Some(dir) = &o.keep
            && (v.b.status == Status::Fail || v.c.status == Status::Fail)
        {
            let at = |s: &str| dir.join(format!("{n:05}-{s}"));
            let w = |r: std::io::Result<()>| r.map_err(|e| e.to_string());
            w(ppm(&at("own.ppm"), &po))?;
            w(ppm(&at("ref.ppm"), &pr))?;
            w(pgm(&at("own-text.pgm"), &po))?;
            w(pgm(&at("ref-text.pgm"), &pr))?;
        }
    }
    writeln!(out, "#system\t{}", own.head.system).map_err(|e| e.to_string())?;
    writeln!(out, "{}", tally.line()).map_err(|e| e.to_string())?;
    Ok(())
}

fn kind(own: bool) -> &'static str {
    if own { "own" } else { "CoreText" }
}

// pages are compared with CoreText's only where it is
fn mac_only() -> Result<(), String> {
    if cfg!(target_os = "macos") {
        Ok(())
    } else {
        Err("compare runs on macOS only".to_owned())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("dump") => opts(&args[1..]).and_then(dump),
        Some("digest") => opts(&args[1..]).and_then(digests),
        Some("compare") => mac_only().and_then(|_| opts(&args[1..])).and_then(compare),
        Some("glyphs") => opts(&args[1..]).and_then(glyphs),
        Some("summary") => summary(&args[1..]),
        _ => Err(format!(
            "usage: madcawl-crosscheck dump|digest|compare|glyphs|summary (this build: {})",
            if OWN {
                "own"
            } else {
                "CoreText and CoreGraphics"
            }
        )),
    };
    if let Err(e) = r {
        eprintln!("madcawl-crosscheck: {e}");
        std::process::exit(2);
    }
}
