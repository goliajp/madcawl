//! Verdicts added up over many pages, in a form that runs over separate parts of the sample set write and
//! a later step adds together: page counts by layer and status, and the distribution of C's coverage
//! ratios as a histogram.

use crate::judge::{Status, Verdict};

/// Width of a histogram bin of coverage ratios.
pub const BIN: f64 = 0.001;
/// Bins up to a ratio of 1; a last bin holds every larger ratio.
pub const BINS: usize = 1001;
// the counts a tally line has before its histograms
const COUNTS: usize = 18;

/// Page counts and ratio histograms.
#[derive(Clone, Debug, PartialEq)]
pub struct Tally {
    pub pages: u64,
    /// Pages one side could not dump
    pub errors: u64,
    /// By layer A, B, C: pass, fail, excluded
    pub layers: [[u64; 3]; 3],
    /// Pages cut short at a paragraph that breaks into lines differently
    pub breaks: u64,
    /// Pages whose fragment lists stop matching outside such a paragraph
    pub structure: u64,
    /// Pages where A left out the right edge of a fragment holding the cut, its width decided by its
    /// content, that moved
    pub held_right: u64,
    /// Pages where A left out the bottom edge of one, its height decided by its content, that moved
    pub held_bottom: u64,
    /// Pages where A left out an edge below the cut's top, of a fragment before it, that moved
    pub beside_cut: u64,
    /// Pages where B and C stopped above the cut, at a box holding it that moved
    pub raised_rows: u64,
    /// Pages excluded at an image's alternative text
    pub alt_cuts: u64,
    /// C's ratios over every box with coverage
    pub all: Vec<u64>,
    /// C's ratios over the boxes whose own sum is above `floor / ratio`, where the share decides
    pub large: Vec<u64>,
}

impl Default for Tally {
    fn default() -> Self {
        Tally {
            pages: 0,
            errors: 0,
            layers: [[0; 3]; 3],
            breaks: 0,
            structure: 0,
            held_right: 0,
            held_bottom: 0,
            beside_cut: 0,
            raised_rows: 0,
            alt_cuts: 0,
            all: vec![0; BINS],
            large: vec![0; BINS],
        }
    }
}

fn bin(ratio: f64) -> usize {
    ((ratio / BIN) as usize).min(BINS - 1)
}

fn slot(s: Status) -> usize {
    match s {
        Status::Pass => 0,
        Status::Fail => 1,
        Status::Excluded => 2,
    }
}

impl Tally {
    /// Counts a page's verdict; `large_from` is the own sum above which a box's ratio also goes in `large`.
    pub fn add(&mut self, v: &Verdict, large_from: u64) {
        self.pages += 1;
        for (k, l) in [&v.a, &v.b, &v.c].into_iter().enumerate() {
            self.layers[k][slot(l.status)] += 1;
        }
        if let Some(c) = &v.cut {
            if c.breaks {
                self.breaks += 1;
            } else if c.excluded.is_none() {
                self.structure += 1;
            }
            self.alt_cuts += u64::from(c.alt && c.excluded.is_some());
        }
        self.held_right += u64::from(v.held_right);
        self.held_bottom += u64::from(v.held_bottom);
        self.beside_cut += u64::from(v.beside_cut);
        self.raised_rows += u64::from(v.raised_rows);
        for &(r, sum) in &v.ratios {
            self.all[bin(r)] += 1;
            if sum > large_from {
                self.large[bin(r)] += 1;
            }
        }
    }

    pub fn merge(&mut self, o: &Tally) {
        self.pages += o.pages;
        self.errors += o.errors;
        for (a, b) in self.layers.iter_mut().zip(&o.layers) {
            for (x, y) in a.iter_mut().zip(b) {
                *x += y;
            }
        }
        self.breaks += o.breaks;
        self.structure += o.structure;
        self.held_right += o.held_right;
        self.held_bottom += o.held_bottom;
        self.beside_cut += o.beside_cut;
        self.raised_rows += o.raised_rows;
        self.alt_cuts += o.alt_cuts;
        for (a, b) in self.all.iter_mut().zip(&o.all) {
            *a += b;
        }
        for (a, b) in self.large.iter_mut().zip(&o.large) {
            *a += b;
        }
    }

    // the counts of the line, in its order
    fn counts(&self) -> [u64; COUNTS] {
        let l = &self.layers;
        [
            self.pages,
            self.errors,
            l[0][0],
            l[0][1],
            l[0][2],
            l[1][0],
            l[1][1],
            l[1][2],
            l[2][0],
            l[2][1],
            l[2][2],
            self.breaks,
            self.structure,
            self.held_right,
            self.held_bottom,
            self.beside_cut,
            self.raised_rows,
            self.alt_cuts,
        ]
    }

    /// The tally as one line, which [`Tally::parse`] reads back.
    pub fn line(&self) -> String {
        let join =
            |h: &[u64], sep: &str| h.iter().map(u64::to_string).collect::<Vec<_>>().join(sep);
        format!(
            "#tally\t{}\t{}\t{}",
            join(&self.counts(), " "),
            join(&self.all, ","),
            join(&self.large, ",")
        )
    }

    /// A tally [`Tally::line`] wrote; a line of another number of counts was written by an older or newer
    /// `compare`, whose counts mean other things, and is refused as such.
    pub fn parse(line: &str) -> Result<Tally, String> {
        let bad = || "a tally that does not read".to_owned();
        let mut f = line.strip_prefix("#tally\t").ok_or_else(bad)?.split('\t');
        let n: Vec<u64> = f
            .next()
            .ok_or_else(bad)?
            .split(' ')
            .map(|s| s.parse().ok())
            .collect::<Option<_>>()
            .ok_or_else(bad)?;
        if n.len() != COUNTS {
            return Err(format!(
                "a tally of {} counts, where this build writes {COUNTS}: the tally's format changed, run \
                 compare again with this build",
                n.len()
            ));
        }
        let hist = |s: Option<&str>| -> Option<Vec<u64>> {
            let v: Vec<u64> = s?
                .split(',')
                .map(|s| s.parse().ok())
                .collect::<Option<_>>()?;
            (v.len() == BINS).then_some(v)
        };
        let (all, large) = (
            hist(f.next()).ok_or_else(bad)?,
            hist(f.next()).ok_or_else(bad)?,
        );
        Ok(Tally {
            pages: n[0],
            errors: n[1],
            layers: [[n[2], n[3], n[4]], [n[5], n[6], n[7]], [n[8], n[9], n[10]]],
            breaks: n[11],
            structure: n[12],
            held_right: n[13],
            held_bottom: n[14],
            beside_cut: n[15],
            raised_rows: n[16],
            alt_cuts: n[17],
            all,
            large,
        })
    }
}

/// The ratio below which a share `q` (0 to 1) of the histogram's entries fall, to a bin's width: the top
/// of the bin the entry at that rank is in. `None` for an empty histogram.
pub fn quantile(h: &[u64], q: f64) -> Option<f64> {
    let total: u64 = h.iter().sum();
    if total == 0 {
        return None;
    }
    let rank = ((total as f64 * q).ceil() as u64).clamp(1, total);
    let mut seen = 0;
    for (k, &c) in h.iter().enumerate() {
        seen += c;
        if seen >= rank {
            return Some((k + 1) as f64 * BIN);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::judge::{Layer, Verdict};

    fn verdict(a: Status, ratios: Vec<(f64, u64)>) -> Verdict {
        let l = |s| Layer {
            status: s,
            why: String::new(),
        };
        Verdict {
            a: l(a),
            b: l(Status::Pass),
            c: l(Status::Excluded),
            cut: None,
            held_right: true,
            held_bottom: false,
            beside_cut: false,
            raised_rows: false,
            ratios,
        }
    }

    #[test]
    fn a_tally_survives_its_line_and_merges() {
        let mut t = Tally::default();
        t.add(
            &verdict(Status::Fail, vec![(0.0101, 900), (0.5, 10), (7.0, 2000)]),
            800,
        );
        t.errors = 2;
        let back = Tally::parse(&t.line()).expect("reads back");
        assert_eq!(back, t);
        assert_eq!(back.layers[0], [0, 1, 0]);
        assert_eq!(back.layers[2], [0, 0, 1]);
        assert_eq!(back.all[10], 1);
        assert_eq!(back.all[500], 1);
        assert_eq!(back.all[BINS - 1], 1, "past 1 goes in the last bin");
        assert_eq!(back.large.iter().sum::<u64>(), 2, "only sums above 800");
        let mut m = Tally::default();
        m.merge(&back);
        m.merge(&back);
        assert_eq!(m.pages, 2);
        assert_eq!(m.errors, 4);
        assert_eq!((m.held_right, m.held_bottom, m.raised_rows), (2, 0, 0));
        assert_eq!(m.all[10], 2);
        assert!(Tally::parse("#tally\t1 2").is_err());
        // a tally of the format before the edges left out were counted
        let old = format!("#tally\t{}\t0\t0", ["0"; 13].join(" "));
        let e = Tally::parse(&old).expect_err("refused");
        assert!(
            e.contains("format changed") && e.contains("13 counts"),
            "{e}"
        );
    }

    #[test]
    fn quantiles_are_the_top_of_the_bin_reached() {
        let mut h = vec![0; BINS];
        assert_eq!(quantile(&h, 0.5), None);
        h[3] = 98;
        h[40] = 2;
        let q = |v: f64| (v * 1e6).round() / 1e6;
        assert_eq!(quantile(&h, 0.5).map(q), Some(0.004));
        assert_eq!(quantile(&h, 0.98).map(q), Some(0.004));
        assert_eq!(quantile(&h, 0.99).map(q), Some(0.041));
    }
}
