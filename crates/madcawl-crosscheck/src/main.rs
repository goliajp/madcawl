//! `madcawl-crosscheck`: the same pages painted by two builds of this tool, one over madcawl's own faces
//! and raster (built with the `own` feature) and one over CoreText and CoreGraphics, and judged by the
//! rules of [`madcawl_crosscheck::judge`].
//!
//!     madcawl-crosscheck dump [OPTIONS]
//!         page paths on stdin, a line each; each page's dump on stdout as soon as it is made
//!     madcawl-crosscheck compare --own <build> --reference <build> [--keep <dir>] [OPTIONS]
//!         page paths on stdin; both builds started as `dump` with the same options, each page asked of
//!         both and judged: a line a page on stdout (path, A, B, C, where comparing stopped, and what
//!         failed first in each layer), then the tally (see `summary`)
//!     madcawl-crosscheck glyphs [OPTIONS]
//!         page paths on stdin; each paragraph of each page as this build shapes it: its text, and its
//!         glyphs as face and glyph id, to see why the two builds' glyphs differ
//!     madcawl-crosscheck summary <file>...
//!         the tallies of `compare` outputs added up: pages by layer and status, and the p50, p90, p99
//!         and p99.9 of C's coverage ratios
//!
//! OPTIONS: `--root <dir>` (stylesheet paths from `/` are read below it), `--font <file>` (added to both
//! sides' faces; repeatable), `--scale <n>` (device pixels per CSS px, 1), `--viewport <w>x<h>` (CSS
//! px, 800x600, as WPT reference tests are drawn). `compare` also takes `--ratio <share>` and `--floor
//! <coverage>`, C's limits (0.08 and 64), and `--keep <dir>`, where it writes, for every page that fails
//! B or C, both bitmaps (PPM) and text images (PGM).
//!
//! A build that crashes on a page is started again; the page counts as an error.

use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use madcawl_crosscheck::dump::{Dumper, OWN, Setup};
use madcawl_crosscheck::judge::{Lines, Status, judge};
use madcawl_crosscheck::model::Page;
use madcawl_crosscheck::stats::{Tally, quantile};
use madcawl_crosscheck::wire::{read_page, write_page};

struct Opts {
    setup: Setup,
    fonts: Vec<PathBuf>,
    // the options as given, for the builds `compare` starts
    pass: Vec<String>,
    own: Option<PathBuf>,
    reference: Option<PathBuf>,
    keep: Option<PathBuf>,
    lines: Lines,
}

fn opts(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        setup: Setup {
            viewport: (800.0, 600.0),
            scale: 1.0,
            root: None,
        },
        fonts: Vec::new(),
        pass: Vec::new(),
        own: None,
        reference: None,
        keep: None,
        lines: Lines::default(),
    };
    let mut it = args.iter();
    while let Some(k) = it.next() {
        let v = it.next().ok_or_else(|| format!("{k} wants a value"))?;
        match k.as_str() {
            "--root" => o.setup.root = Some(PathBuf::from(v)),
            "--font" => o.fonts.push(PathBuf::from(v)),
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
            _ => return Err(format!("unknown option {k}")),
        }
        if !matches!(
            k.as_str(),
            "--own" | "--reference" | "--keep" | "--ratio" | "--floor"
        ) {
            o.pass.extend([k.clone(), v.clone()]);
        }
    }
    Ok(o)
}

fn glyphs(o: Opts) -> Result<(), String> {
    let mut d = Dumper::new(o.setup, &o.fonts)?;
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
    let mut d = Dumper::new(o.setup, &o.fonts)?;
    let out = std::io::stdout();
    let mut out = BufWriter::new(out.lock());
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let page = d.page(Path::new(line.trim_end()));
        write_page(&page, &mut out).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// A build running `dump`.
struct Build {
    bin: PathBuf,
    args: Vec<String>,
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Build {
    fn start(bin: &Path, args: &[String]) -> Result<Build, String> {
        let mut child = Command::new(bin)
            .arg("dump")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{}: {e}", bin.display()))?;
        let input = child.stdin.take().expect("piped");
        let output = BufReader::new(child.stdout.take().expect("piped"));
        Ok(Build {
            bin: bin.to_owned(),
            args: args.to_vec(),
            child,
            input,
            output,
        })
    }

    fn ask(&mut self, path: &str) -> std::io::Result<()> {
        writeln!(self.input, "{path}")?;
        self.input.flush()
    }

    // the answer to the last question; a build that has died is started again and the page is an error
    fn answer(&mut self) -> Result<Page, String> {
        match read_page(&mut self.output) {
            Ok(p) => Ok(p),
            Err(e) => {
                let _ = self.child.kill();
                let status = self.child.wait().map_err(|e| e.to_string())?;
                *self = Build::start(&self.bin, &self.args)?;
                Ok(Page {
                    error: Some(format!("the build stopped ({status}): {e}")),
                    ..Page::default()
                })
            }
        }
    }
}

fn ppm(path: &Path, p: &Page) -> std::io::Result<()> {
    let mut f = BufWriter::new(std::fs::File::create(path)?);
    write!(f, "P6\n{} {}\n255\n", p.width_px, p.height_px)?;
    for px in p.bitmap.as_chunks::<4>().0 {
        f.write_all(&[px[2], px[1], px[0]])?;
    }
    f.flush()
}

fn pgm(path: &Path, p: &Page) -> std::io::Result<()> {
    let mut f = BufWriter::new(std::fs::File::create(path)?);
    write!(f, "P5\n{} {}\n255\n", p.width_px, p.height_px)?;
    f.write_all(&p.text)?;
    f.flush()
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n'], " ")
}

fn compare(o: Opts) -> Result<(), String> {
    let own_bin = o.own.as_deref().ok_or("--own is needed")?;
    let ref_bin = o.reference.as_deref().ok_or("--reference is needed")?;
    let mut own = Build::start(own_bin, &o.pass)?;
    let mut reference = Build::start(ref_bin, &o.pass)?;
    let lines = o.lines;
    let large_from = (lines.floor as f64 / lines.ratio) as u64;
    let mut tally = Tally::default();
    let out = std::io::stdout();
    let mut out = out.lock();
    for (n, line) in std::io::stdin().lock().lines().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        let path = line.trim_end();
        own.ask(path).map_err(|e| e.to_string())?;
        reference.ask(path).map_err(|e| e.to_string())?;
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
                    "excluded@{}: {}",
                    c.index,
                    c.excluded.as_deref().unwrap_or("")
                )
            }
            Some(c) if c.breaks => format!("breaks@{}", c.index),
            Some(c) => format!("structure@{}", c.index),
        };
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
    writeln!(out, "{}", tally.line()).map_err(|e| e.to_string())?;
    Ok(())
}

fn summary(files: &[String]) -> Result<(), String> {
    let mut t = Tally::default();
    let mut found = 0;
    for f in files {
        let text = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
        for l in text.lines().filter(|l| l.starts_with("#tally")) {
            t.merge(&Tally::parse(l).ok_or_else(|| format!("{f}: a tally that does not read"))?);
            found += 1;
        }
    }
    if found != files.len() {
        return Err(format!("{found} tallies in {} files", files.len()));
    }
    println!("pages {} errors {}", t.pages, t.errors);
    for (name, l) in ["A", "B", "C"].iter().zip(&t.layers) {
        println!("{name} pass {} fail {} excluded {}", l[0], l[1], l[2]);
    }
    println!(
        "cut at different line breaks {} at fragment lists out of step {}",
        t.breaks, t.structure
    );
    for (name, h) in [("all", &t.all), ("large", &t.large)] {
        let q = |v| quantile(h, v).map_or("-".to_owned(), |r| format!("{r:.3}"));
        println!(
            "C ratios ({name}, {} boxes): p50 {} p90 {} p99 {} p99.9 {}",
            h.iter().sum::<u64>(),
            q(0.5),
            q(0.9),
            q(0.99),
            q(0.999)
        );
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("dump") => opts(&args[1..]).and_then(dump),
        Some("compare") => opts(&args[1..]).and_then(compare),
        Some("glyphs") => opts(&args[1..]).and_then(glyphs),
        Some("summary") => summary(&args[1..]),
        _ => Err(format!(
            "usage: madcawl-crosscheck dump|compare|glyphs|summary (this build: {})",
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
