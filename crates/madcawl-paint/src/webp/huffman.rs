//! Canonical prefix codes from symbol counts, no longer than a limit, and how VP8L writes them.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::bits::Bits;

/// The longest code of a VP8L alphabet, and of the code that codes their lengths.
pub(super) const MAX_LEN: u8 = 15;
const MAX_LEN_CODE_LEN: u8 = 7;

/// The order the lengths of the code-length code are written in.
const LEN_CODE_ORDER: [usize; 19] = [
    17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
];

/// A prefix code: each symbol's length and its code, bit-reversed to be written first bit first.
pub(super) struct Code {
    pub lens: Vec<u8>,
    codes: Vec<u16>,
    /// At most one symbol is used: a decoder reads no bits for it
    single: bool,
}

impl Code {
    /// A complete prefix code for `counts` with no length over `limit` (rare counts are raised until it fits, so it is optimal only when no raising was needed); a lone used symbol gets length 1.
    pub(super) fn new(counts: &[u32], limit: u8) -> Code {
        let used = counts.iter().filter(|&&c| c > 0).count();
        let mut lens = vec![0u8; counts.len()];
        if used <= 1 {
            if let Some(s) = counts.iter().position(|&c| c > 0) {
                lens[s] = 1;
            }
        } else {
            lens = limited(counts, limit);
        }
        let codes = canonical(&lens);
        Code {
            lens,
            codes,
            single: used <= 1,
        }
    }

    pub(super) fn put(&self, bits: &mut Bits, sym: usize) {
        if !self.single {
            bits.put(self.codes[sym] as u32, self.lens[sym] as u32);
        }
    }
}

/// Huffman lengths no longer than `limit`: rare symbols' counts are raised to a floor, doubled until the
/// tree is shallow enough; at worst every count is equal and the tree is balanced, so it always ends.
fn limited(counts: &[u32], limit: u8) -> Vec<u8> {
    let mut floor = 1u32;
    loop {
        let lens = depths(counts, floor);
        if lens.iter().all(|&l| l <= limit) {
            return lens;
        }
        floor = floor.saturating_mul(2);
    }
}

// each used symbol's depth in a Huffman tree of its count raised to `floor`
fn depths(counts: &[u32], floor: u32) -> Vec<u8> {
    let n = counts.len();
    let mut parent = vec![usize::MAX; n];
    let mut heap: BinaryHeap<Reverse<(u64, usize)>> = counts
        .iter()
        .enumerate()
        .filter(|(_, c)| **c > 0)
        .map(|(s, &c)| Reverse((c.max(floor) as u64, s)))
        .collect();
    while heap.len() > 1 {
        let Reverse((wa, a)) = heap.pop().expect("two in the heap");
        let Reverse((wb, b)) = heap.pop().expect("two in the heap");
        let id = parent.len();
        parent.push(usize::MAX);
        parent[a] = id;
        parent[b] = id;
        heap.push(Reverse((wa + wb, id)));
    }
    (0..n)
        .map(|s| {
            let mut d = 0u8;
            let mut at = s;
            while parent[at] != usize::MAX {
                at = parent[at];
                d = d.saturating_add(1);
            }
            d
        })
        .collect()
}

// codes in order of length, then of symbol, as deflate assigns them
fn canonical(lens: &[u8]) -> Vec<u16> {
    let mut count = [0u16; 16];
    for &l in lens {
        count[l as usize] += 1;
    }
    count[0] = 0;
    let mut next = [0u16; 16];
    let mut code = 0u16;
    for l in 1..16 {
        code = (code + count[l - 1]) << 1;
        next[l] = code;
    }
    lens.iter()
        .map(|&l| {
            if l == 0 {
                return 0;
            }
            let c = next[l as usize];
            next[l as usize] += 1;
            c.reverse_bits() >> (16 - l)
        })
        .collect()
}

/// Writes the code for `counts` and returns it: a simple code when at most one symbol, below 256, is
/// used, else a normal one whose lengths are written with a code of their own.
pub(super) fn write(bits: &mut Bits, counts: &[u32]) -> Code {
    let used: Vec<usize> = (0..counts.len()).filter(|&s| counts[s] > 0).collect();
    if let [] | [0..=255] = used.as_slice() {
        let s = used.first().copied().unwrap_or(0) as u32;
        // simple, one symbol, in 1 bit or 8
        bits.put(1, 1);
        bits.put(0, 1);
        if s > 1 {
            bits.put(1, 1);
            bits.put(s, 8);
        } else {
            bits.put(0, 1);
            bits.put(s, 1);
        }
        return Code::new(counts, MAX_LEN);
    }
    let code = Code::new(counts, MAX_LEN);
    let tokens = len_tokens(&code.lens);
    let mut hist = [0u32; 19];
    for &(t, _) in &tokens {
        hist[t as usize] += 1;
    }
    let lc = Code::new(&hist, MAX_LEN_CODE_LEN);
    bits.put(0, 1);
    let last = LEN_CODE_ORDER
        .iter()
        .rposition(|&s| lc.lens[s] > 0)
        .unwrap_or(0);
    let n = (last + 1).max(4);
    bits.put(n as u32 - 4, 4);
    for &s in &LEN_CODE_ORDER[..n] {
        bits.put(lc.lens[s] as u32, 3);
    }
    // every symbol of the alphabet has its length written
    bits.put(0, 1);
    for (t, extra) in tokens {
        lc.put(bits, t as usize);
        match t {
            17 => bits.put(extra as u32, 3),
            18 => bits.put(extra as u32, 7),
            _ => {}
        }
    }
    code
}

// the lengths as code-length symbols: 0–15 themselves, 17 and 18 runs of 3–10 and 11–138 zeros
fn len_tokens(lens: &[u8]) -> Vec<(u8, u8)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lens.len() {
        if lens[i] != 0 {
            out.push((lens[i], 0));
            i += 1;
            continue;
        }
        let run = lens[i..].iter().take(138).take_while(|&&l| l == 0).count();
        match run {
            11.. => out.push((18, (run - 11) as u8)),
            3.. => out.push((17, (run - 3) as u8)),
            _ => {
                out.push((0, 0));
                i += 1;
                continue;
            }
        }
        i += run;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kraft(lens: &[u8]) -> f64 {
        lens.iter()
            .filter(|&&l| l > 0)
            .map(|&l| 1.0 / (1u64 << l) as f64)
            .sum()
    }

    #[test]
    fn skewed_counts_are_limited_and_complete() {
        // fibonacci counts make a plain Huffman tree as deep as there are symbols
        let mut counts = vec![0u32; 40];
        let (mut a, mut b) = (1u32, 1u32);
        for c in &mut counts[..30] {
            *c = a;
            (a, b) = (b, a.saturating_add(b));
        }
        assert!(depths(&counts, 1).iter().any(|&l| l > MAX_LEN));
        let lens = limited(&counts, MAX_LEN);
        assert!(lens.iter().all(|&l| l <= MAX_LEN));
        assert_eq!(kraft(&lens), 1.0);
        assert!(lens[30..].iter().all(|&l| l == 0));
        let seven = limited(&counts[..19], MAX_LEN_CODE_LEN);
        assert!(seven.iter().all(|&l| l <= MAX_LEN_CODE_LEN));
        assert_eq!(kraft(&seven), 1.0);
    }

    #[test]
    fn canonical_codes_are_prefix_free() {
        let lens = [2u8, 1, 3, 3, 0];
        let codes = canonical(&lens);
        // deflate's example: b=0, a=10, c=110, d=111, written reversed
        assert_eq!(codes[1], 0b0);
        assert_eq!(codes[0], 0b01);
        assert_eq!(codes[2], 0b011);
        assert_eq!(codes[3], 0b111);
    }

    #[test]
    fn zero_runs_take_the_repeat_symbols() {
        let mut lens = vec![0u8; 150];
        lens[0] = 3;
        lens[5] = 2;
        lens[149] = 1;
        let t = len_tokens(&lens);
        // 3, four zeros, 2, 143 zeros (138 and 5), 1
        assert_eq!(t, vec![(3, 0), (17, 1), (2, 0), (18, 127), (17, 2), (1, 0)]);
    }
}
