//! one scan: checking its parameters against the frame, then walking its MCUs with restart intervals

use super::entropy::{self, Band};
use super::huffman::{Bits, Huffman};
use super::markers::{Frame, Scan};
use crate::Error;

pub(super) struct Tables {
    pub quant: [Option<[u16; 64]>; 4],
    pub dc: [Option<Huffman>; 4],
    pub ac: [Option<Huffman>; 4],
    /// MCUs per restart interval, 0 for none
    pub restart: usize,
}

/// What a scan carries over from one MCU to the next.
struct State {
    kind: Kind,
    band: Band,
    preds: [i32; 4],
    eobrun: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Sequential,
    DcFirst,
    DcRefine,
    AcFirst,
    AcRefine,
}

fn kind(f: &Frame, s: &Scan) -> Result<Kind, Error> {
    if !f.progressive {
        return Ok(Kind::Sequential);
    }
    // the checks of libjpeg's jdphuff start_pass
    let bad = if s.ss == 0 { s.se != 0 } else { s.se < s.ss || s.se > 63 || s.comps.len() != 1 };
    if bad || (s.ah != 0 && s.al + 1 != s.ah) || s.al > 13 {
        return Err(Error::Malformed);
    }
    Ok(match (s.ss == 0, s.ah == 0) {
        (true, true) => Kind::DcFirst,
        (true, false) => Kind::DcRefine,
        (false, true) => Kind::AcFirst,
        (false, false) => Kind::AcRefine,
    })
}

/// Blocks the scan visits, for the caller's work budget.
pub(super) fn cost(f: &Frame, s: &Scan) -> usize {
    if let [only] = s.comps.as_slice() {
        let (w, h) = f.comps[only.ci].used_blocks();
        w * h
    } else {
        let per: usize = s.comps.iter().map(|c| f.comps[c.ci].h * f.comps[c.ci].v).sum();
        f.mcux * f.mcuy * per
    }
}

/// Checks the scan against the frame and tables and latches the quantization tables of its components.
pub(super) fn prepare(f: &mut Frame, s: &Scan, t: &Tables) -> Result<(), Error> {
    let k = kind(f, s)?;
    if s.comps.len() > 1 && s.comps.iter().map(|c| f.comps[c.ci].h * f.comps[c.ci].v).sum::<usize>() > 10 {
        return Err(Error::Malformed);
    }
    for c in &s.comps {
        let needs_dc = matches!(k, Kind::Sequential | Kind::DcFirst);
        let needs_ac = matches!(k, Kind::Sequential | Kind::AcFirst | Kind::AcRefine);
        if needs_dc && !t.dc[c.td].as_ref().is_some_and(|h| h.dc_ok) || needs_ac && t.ac[c.ta].is_none() {
            return Err(Error::Malformed);
        }
        let comp = &mut f.comps[c.ci];
        if comp.quant.is_none() {
            comp.quant = Some(t.quant[comp.tq].ok_or(Error::Malformed)?);
        }
    }
    Ok(())
}

/// Decodes the scan's entropy-coded data starting at `start` and returns where marker parsing resumes.
/// A scan stops at the first MCU that needed bits past its data (the rest of its coefficients stay as they
/// were) and, without restart intervals, at the first corrupt code.
pub(super) fn decode(f: &mut Frame, s: &Scan, t: &Tables, bytes: &[u8], start: usize) -> Result<usize, Error> {
    let mut st = State {
        kind: kind(f, s)?,
        band: Band {
            ss: s.ss,
            se: s.se,
            al: s.al,
        },
        preds: [0; 4],
        eobrun: 0,
    };
    let mut b = Bits::new(bytes, start);
    let single = s.comps.len() == 1;
    let (across, total) = if single {
        let (w, h) = f.comps[s.comps[0].ci].used_blocks();
        (w, w * h)
    } else {
        (f.mcux, f.mcux * f.mcuy)
    };
    let ri = t.restart;
    let mut m = 0;
    while m < total {
        if ri > 0 && m > 0 && m % ri == 0 {
            if !b.restart() {
                break;
            }
            st.preds = [0; 4];
            st.eobrun = 0;
        }
        let ok = mcu(f, s, t, &mut st, &mut b, (m % across, m / across));
        if b.overrun() {
            break;
        }
        if !ok {
            if ri == 0 || !b.seek_restart() {
                break;
            }
            m = (m / ri + 1) * ri;
            continue;
        }
        m += 1;
    }
    Ok(b.resume())
}

/// One MCU of the scan at `(mx, my)` in MCU units; false at a corrupt code.
fn mcu(f: &mut Frame, s: &Scan, t: &Tables, st: &mut State, b: &mut Bits, (mx, my): (usize, usize)) -> bool {
    let single = s.comps.len() == 1;
    for (si, sc) in s.comps.iter().enumerate() {
        let comp = &mut f.comps[sc.ci];
        let (bh, bv) = if single { (1, 1) } else { (comp.h, comp.v) };
        let (dc, ac) = (t.dc[sc.td].as_ref(), t.ac[sc.ta].as_ref());
        for by in 0..bv {
            for bx in 0..bh {
                let blk = &mut comp.coefs[(my * bv + by) * comp.bw + mx * bh + bx];
                let ok = match (st.kind, dc, ac) {
                    (Kind::Sequential, Some(dc), Some(ac)) => entropy::sequential(b, dc, ac, &mut st.preds[si], blk),
                    (Kind::DcFirst, Some(dc), _) => entropy::dc_first(b, dc, &mut st.preds[si], s.al, blk),
                    (Kind::DcRefine, _, _) => {
                        entropy::dc_refine(b, s.al, blk);
                        true
                    }
                    (Kind::AcFirst, _, Some(ac)) => entropy::ac_first(b, ac, &st.band, &mut st.eobrun, blk),
                    (Kind::AcRefine, _, Some(ac)) => entropy::ac_refine(b, ac, &st.band, &mut st.eobrun, blk),
                    _ => false,
                };
                if !ok {
                    return false;
                }
            }
        }
    }
    true
}
