//! What `compare` keeps of a failing page, and the tallies of `compare` outputs added up.

use std::io::{BufWriter, Write};
use std::path::Path;

use madcawl_crosscheck::model::Page;
use madcawl_crosscheck::stats::{Tally, quantile};

pub fn ppm(path: &Path, p: &Page) -> std::io::Result<()> {
    let mut f = BufWriter::new(std::fs::File::create(path)?);
    write!(f, "P6\n{} {}\n255\n", p.width_px, p.height_px)?;
    for px in p.bitmap.as_chunks::<4>().0 {
        f.write_all(&[px[2], px[1], px[0]])?;
    }
    f.flush()
}

pub fn pgm(path: &Path, p: &Page) -> std::io::Result<()> {
    let mut f = BufWriter::new(std::fs::File::create(path)?);
    write!(f, "P5\n{} {}\n255\n", p.width_px, p.height_px)?;
    f.write_all(&p.text)?;
    f.flush()
}

pub fn summary(files: &[String]) -> Result<(), String> {
    let mut t = Tally::default();
    let mut found = 0;
    let mut systems: Vec<String> = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
        for s in text.lines().filter_map(|l| l.strip_prefix("#system\t")) {
            if !systems.iter().any(|x| x == s) {
                systems.push(s.to_owned());
            }
        }
        for l in text.lines().filter(|l| l.starts_with("#tally")) {
            t.merge(&Tally::parse(l).map_err(|e| format!("{f}: {e}"))?);
            found += 1;
        }
    }
    if found != files.len() {
        return Err(format!("{found} tallies in {} files", files.len()));
    }
    println!("system {}", systems.join(" / "));
    println!("pages {} errors {}", t.pages, t.errors);
    for (name, l) in ["A", "B", "C"].iter().zip(&t.layers) {
        println!("{name} pass {} fail {} excluded {}", l[0], l[1], l[2]);
    }
    println!(
        "cut at different line breaks {} at fragment lists out of step {}",
        t.breaks, t.structure
    );
    println!(
        "sized past the cut: A holder right edges left out that moved {} bottom edges {} edges below the cut's top {} B and C rows stopped higher {}",
        t.held_right, t.held_bottom, t.beside_cut, t.raised_rows
    );
    println!("excluded at an image's alternative text {}", t.alt_cuts);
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
