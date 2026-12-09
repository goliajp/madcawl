//! one scan: checking its parameters against the frame, then walking its MCUs with restart intervals

use super::bits::Bits;
use super::entropy::{self, Band};
use super::huffman::{Huffman, Spec};
use super::markers::{Frame, Scan};
use super::output::Render;
use crate::Error;

pub(super) struct Tables {
    pub quant: [Option<[u16; 64]>; 4],
    pub dc: [Option<Spec>; 4],
    pub ac: [Option<Spec>; 4],
    /// MCUs per restart interval, 0 for none
    pub restart: usize,
}

/// The huffman tables of one scan, built from their specs when the scan starts.
pub(super) struct Coders {
    kind: Kind,
    dc: [Option<Huffman>; 4],
    ac: [Option<Huffman>; 4],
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

/// The work of the scan for the caller's budget: coefficients per block it may visit, times blocks.
pub(super) fn cost(f: &Frame, s: &Scan) -> usize {
    let blocks = if let [only] = s.comps.as_slice() {
        let (w, h) = f.comps[only.ci].used_blocks();
        w.saturating_mul(h)
    } else {
        let per: usize = s.comps.iter().map(|c| f.comps[c.ci].h * f.comps[c.ci].v).sum();
        f.mcux.saturating_mul(f.mcuy).saturating_mul(per)
    };
    let band = if f.progressive { s.se.saturating_sub(s.ss) + 1 } else { 64 };
    blocks.saturating_mul(band)
}

/// Checks the scan against the frame and tables, builds the huffman tables it uses and latches the
/// quantization tables of its components.
pub(super) fn prepare(f: &mut Frame, s: &Scan, t: &Tables) -> Result<Coders, Error> {
    let k = kind(f, s)?;
    if s.comps.len() > 1 && s.comps.iter().map(|c| f.comps[c.ci].h * f.comps[c.ci].v).sum::<usize>() > 10 {
        return Err(Error::Malformed);
    }
    let mut coders = Coders {
        kind: k,
        dc: [None, None, None, None],
        ac: [None, None, None, None],
    };
    let needs_dc = matches!(k, Kind::Sequential | Kind::DcFirst);
    let needs_ac = matches!(k, Kind::Sequential | Kind::AcFirst | Kind::AcRefine);
    for c in &s.comps {
        if needs_dc && coders.dc[c.td].is_none() {
            coders.dc[c.td] = Some(Huffman::new(t.dc[c.td].as_ref().ok_or(Error::Malformed)?, true)?);
        }
        if needs_ac && coders.ac[c.ta].is_none() {
            coders.ac[c.ta] = Some(Huffman::new(t.ac[c.ta].as_ref().ok_or(Error::Malformed)?, false)?);
        }
        let comp = &mut f.comps[c.ci];
        if comp.quant.is_none() {
            comp.quant = Some(t.quant[comp.tq].ok_or(Error::Malformed)?);
        }
    }
    Ok(coders)
}

/// Decodes the scan's entropy-coded data starting at `start` and returns where marker parsing resumes.
///
/// As in libjpeg, an MCU that needs bits past the data of its restart interval is decoded with zero bits
/// and the rest of that interval is skipped (its coefficients stay as they were); the next interval
/// decodes again once its RSTn marker is found. With `out` the frame holds one MCU row of coefficients
/// at a time and each row is handed to `out` as soon as it is decoded.
pub(super) fn decode(f: &mut Frame, s: &Scan, c: &Coders, ri: usize, bytes: &[u8], start: usize, mut out: Option<&mut Render>) -> usize {
    let mut st = State {
        kind: c.kind,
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
    let (across, down) = if single { f.comps[s.comps[0].ci].used_blocks() } else { (f.mcux, f.mcuy) };
    let mut rst = 0u8;
    for my in 0..down {
        if out.is_some() {
            for sc in &s.comps {
                let comp = &mut f.comps[sc.ci];
                comp.row0 = if single { my } else { my * comp.v };
                comp.coefs.fill([0; 64]);
            }
        }
        for mx in 0..across {
            let m = my * across + mx;
            if ri > 0 && m > 0 && m % ri == 0 {
                b.restart(rst);
                rst = rst.wrapping_add(1) & 7;
                st.preds = [0; 4];
                st.eobrun = 0;
            }
            if !b.overrun() {
                mcu(f, s, c, &mut st, &mut b, (mx, my));
            }
        }
        if let Some(r) = out.as_deref_mut() {
            r.store(f);
            r.emit();
        }
    }
    b.resume()
}

/// One MCU of the scan at `(mx, my)` in MCU units.
fn mcu(f: &mut Frame, s: &Scan, c: &Coders, st: &mut State, b: &mut Bits, (mx, my): (usize, usize)) {
    let single = s.comps.len() == 1;
    for (si, sc) in s.comps.iter().enumerate() {
        let comp = &mut f.comps[sc.ci];
        let (bh, bv) = if single { (1, 1) } else { (comp.h, comp.v) };
        let (dc, ac) = (c.dc[sc.td].as_ref(), c.ac[sc.ta].as_ref());
        for by in 0..bv {
            for bx in 0..bh {
                let blk = &mut comp.coefs[(my * bv + by - comp.row0) * comp.bw + mx * bh + bx];
                match (st.kind, dc, ac) {
                    (Kind::Sequential, Some(dc), Some(ac)) => entropy::sequential(b, dc, ac, &mut st.preds[si], blk),
                    (Kind::DcFirst, Some(dc), _) => entropy::dc_first(b, dc, &mut st.preds[si], s.al, blk),
                    (Kind::DcRefine, _, _) => entropy::dc_refine(b, s.al, blk),
                    (Kind::AcFirst, _, Some(ac)) => entropy::ac_first(b, ac, &st.band, &mut st.eobrun, blk),
                    (Kind::AcRefine, _, Some(ac)) => entropy::ac_refine(b, ac, &st.band, &mut st.eobrun, blk),
                    _ => {}
                }
            }
        }
    }
}
