//! Writing small sfnt fonts for tests, table by table.

pub(crate) fn u16s(out: &mut Vec<u8>, vs: &[u16]) {
    for v in vs {
        out.extend_from_slice(&v.to_be_bytes());
    }
}

fn u32s(out: &mut Vec<u8>, vs: &[u32]) {
    for v in vs {
        out.extend_from_slice(&v.to_be_bytes());
    }
}

/// A font of `tables`, its table directory placing them from `base` (the font's offset in a collection).
pub(crate) fn sfnt(tables: &[(&[u8; 4], Vec<u8>)], base: usize) -> Vec<u8> {
    let n = tables.len();
    let mut out = Vec::new();
    u32s(&mut out, &[0x0001_0000]);
    u16s(&mut out, &[n as u16, 0, 0, 0]);
    let mut at = base + 12 + 16 * n;
    for (tag, data) in tables {
        out.extend_from_slice(*tag);
        u32s(&mut out, &[0, at as u32, data.len() as u32]);
        at += data.len().next_multiple_of(4);
    }
    for (_, data) in tables {
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

/// A collection of fonts, each made by `make` from its offset in the file.
pub(crate) fn collection(fonts: &[&dyn Fn(usize) -> Vec<u8>]) -> Vec<u8> {
    let header = 12 + 4 * fonts.len();
    let mut out = b"ttcf".to_vec();
    u32s(&mut out, &[0x0001_0000, fonts.len() as u32]);
    let mut body = Vec::new();
    for make in fonts {
        let off = header + body.len();
        u32s(&mut out, &[off as u32]);
        body.extend(make(off));
    }
    out.extend(body);
    out
}

pub(crate) fn head(upem: u16, long_loca: bool, mac_style: u16) -> Vec<u8> {
    let mut t = vec![0; 54];
    t[18..20].copy_from_slice(&upem.to_be_bytes());
    t[44..46].copy_from_slice(&mac_style.to_be_bytes());
    t[50..52].copy_from_slice(&u16::from(long_loca).to_be_bytes());
    t
}

pub(crate) fn hhea(ascender: i16, descender: i16, gap: i16, metrics: u16) -> Vec<u8> {
    let mut t = vec![0; 36];
    t[4..6].copy_from_slice(&ascender.to_be_bytes());
    t[6..8].copy_from_slice(&descender.to_be_bytes());
    t[8..10].copy_from_slice(&gap.to_be_bytes());
    t[34..36].copy_from_slice(&metrics.to_be_bytes());
    t
}

pub(crate) fn maxp(glyphs: u16) -> Vec<u8> {
    let mut t = vec![0, 0, 0x50, 0];
    u16s(&mut t, &[glyphs]);
    t
}

pub(crate) fn hmtx(advances: &[u16]) -> Vec<u8> {
    let mut t = Vec::new();
    for &a in advances {
        u16s(&mut t, &[a, 0]);
    }
    t
}

/// `OS/2` version 4: weight, width, fsSelection, typographic ascender, descender and gap, x and cap heights.
pub(crate) fn os2(
    weight: u16,
    width: u16,
    selection: u16,
    typo: [i16; 3],
    heights: [i16; 2],
) -> Vec<u8> {
    let mut t = vec![0; 96];
    let mut put = |at: usize, v: u16| t[at..at + 2].copy_from_slice(&v.to_be_bytes());
    put(0, 4);
    put(4, weight);
    put(6, width);
    put(62, selection);
    put(68, typo[0] as u16);
    put(70, typo[1] as u16);
    put(72, typo[2] as u16);
    put(86, heights[0] as u16);
    put(88, heights[1] as u16);
    t
}

pub(crate) fn post(position: i16, thickness: i16) -> Vec<u8> {
    let mut t = vec![0; 32];
    t[0..4].copy_from_slice(&0x0003_0000u32.to_be_bytes());
    t[8..10].copy_from_slice(&position.to_be_bytes());
    t[10..12].copy_from_slice(&thickness.to_be_bytes());
    t
}

/// A `name` table of Windows Unicode US English records.
pub(crate) fn name(names: &[(u16, &str)]) -> Vec<u8> {
    let mut strings = Vec::new();
    let mut t = Vec::new();
    u16s(
        &mut t,
        &[0, names.len() as u16, 6 + 12 * names.len() as u16],
    );
    for (id, s) in names {
        let start = strings.len() as u16;
        for u in s.encode_utf16() {
            u16s(&mut strings, &[u]);
        }
        u16s(
            &mut t,
            &[3, 1, 0x409, *id, strings.len() as u16 - start, start],
        );
    }
    t.extend(strings);
    t
}

/// A `cmap` with a format 4 subtable (one segment per character, through idDelta) for the BMP characters of
/// `map` and a format 12 one for all of them.
pub(crate) fn cmap(map: &[(u32, u16)]) -> Vec<u8> {
    let mut sorted = map.to_vec();
    sorted.sort();
    let bmp: Vec<_> = sorted.iter().filter(|m| m.0 < 0xFFFF).collect();
    let seg = bmp.len() + 1;
    let mut f4 = Vec::new();
    u16s(
        &mut f4,
        &[4, (16 + 8 * seg) as u16, 0, 2 * seg as u16, 0, 0, 0],
    );
    let ends: Vec<u16> = bmp.iter().map(|m| m.0 as u16).chain([0xFFFF]).collect();
    u16s(&mut f4, &ends);
    u16s(&mut f4, &[0]);
    u16s(&mut f4, &ends);
    let deltas: Vec<u16> = bmp
        .iter()
        .map(|m| m.1.wrapping_sub(m.0 as u16))
        .chain([1])
        .collect();
    u16s(&mut f4, &deltas);
    u16s(&mut f4, &vec![0; seg]);
    let mut f12 = Vec::new();
    u16s(&mut f12, &[12, 0]);
    u32s(
        &mut f12,
        &[16 + 12 * sorted.len() as u32, 0, sorted.len() as u32],
    );
    for &(cp, g) in &sorted {
        u32s(&mut f12, &[cp, cp, g as u32]);
    }
    let mut t = Vec::new();
    u16s(&mut t, &[0, 2, 3, 1]);
    u32s(&mut t, &[20]);
    u16s(&mut t, &[3, 10]);
    u32s(&mut t, &[20 + f4.len() as u32]);
    t.extend(f4);
    t.extend(f12);
    t
}

/// A simple glyph of `contours`, each a list of (x, y, on curve) points, with short and repeated flags where
/// they fit.
pub(crate) fn simple_glyph(contours: &[&[(i16, i16, bool)]]) -> Vec<u8> {
    let pts: Vec<_> = contours.iter().flat_map(|c| c.iter().copied()).collect();
    let (xs, ys): (Vec<i16>, Vec<i16>) = pts.iter().map(|p| (p.0, p.1)).unzip();
    let mut t = Vec::new();
    u16s(&mut t, &[contours.len() as u16]);
    let lo = |v: &[i16]| v.iter().copied().min().unwrap_or(0);
    let hi = |v: &[i16]| v.iter().copied().max().unwrap_or(0);
    let (x0, x1, y0, y1) = (lo(&xs), hi(&xs), lo(&ys), hi(&ys));
    u16s(&mut t, &[x0 as u16, y0 as u16, x1 as u16, y1 as u16]);
    let mut end = 0;
    for c in contours {
        end += c.len();
        u16s(&mut t, &[end as u16 - 1]);
    }
    u16s(&mut t, &[0]);
    let (mut flags, mut xb, mut yb) = (Vec::new(), Vec::new(), Vec::new());
    let (mut px, mut py) = (0i16, 0i16);
    for &(x, y, on) in &pts {
        let mut f = u8::from(on);
        f |= coord(x - px, 2, 16, &mut xb);
        f |= coord(y - py, 4, 32, &mut yb);
        (px, py) = (x, y);
        match flags.last_mut() {
            Some((last, n)) if *last == f && *n < 255 => *n += 1,
            _ => flags.push((f, 0u8)),
        }
    }
    for (f, n) in flags {
        if n > 0 {
            t.extend([f | 8, n]);
        } else {
            t.push(f);
        }
    }
    t.extend(xb);
    t.extend(yb);
    t
}

fn coord(d: i16, short: u8, same: u8, out: &mut Vec<u8>) -> u8 {
    if d == 0 {
        same
    } else if d.unsigned_abs() < 256 {
        out.push(d.unsigned_abs() as u8);
        short | if d > 0 { same } else { 0 }
    } else {
        out.extend_from_slice(&d.to_be_bytes());
        0
    }
}

/// A composite glyph of (glyph, dx, dy, uniform scale in 2.14 or 0 for none) components.
pub(crate) fn composite_glyph(parts: &[(u16, i16, i16, i16)]) -> Vec<u8> {
    let mut t = Vec::new();
    u16s(&mut t, &[0xFFFF, 0, 0, 0, 0]);
    for (k, &(g, dx, dy, scale)) in parts.iter().enumerate() {
        let more = if k + 1 < parts.len() { 0x20 } else { 0 };
        let scaled = if scale != 0 { 8 } else { 0 };
        u16s(&mut t, &[1 | 2 | more | scaled, g, dx as u16, dy as u16]);
        if scale != 0 {
            u16s(&mut t, &[scale as u16]);
        }
    }
    t
}

/// `glyf` and long `loca` tables of `glyphs`.
pub(crate) fn glyf_loca(glyphs: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>) {
    let (mut glyf, mut loca) = (Vec::new(), Vec::new());
    for g in glyphs {
        u32s(&mut loca, &[glyf.len() as u32]);
        glyf.extend(g);
        glyf.resize(glyf.len().next_multiple_of(4), 0);
    }
    u32s(&mut loca, &[glyf.len() as u32]);
    (glyf, loca)
}

pub(crate) fn coverage(glyphs: &[u16]) -> Vec<u8> {
    let mut t = Vec::new();
    u16s(&mut t, &[1, glyphs.len() as u16]);
    u16s(&mut t, glyphs);
    t
}

/// A `GSUB` or `GPOS` table with one script, its default language system, and one feature whose one lookup
/// of `kind` and `flag` has `subtables`, each wrapped in an extension subtable of type `extension` if given.
pub(crate) fn layout(
    script: &[u8; 4],
    feature: &[u8; 4],
    kind: u16,
    flag: u16,
    subtables: &[Vec<u8>],
    extension: Option<u16>,
) -> Vec<u8> {
    let mut t = Vec::new();
    u16s(&mut t, &[1, 0, 10, 30, 44]);
    t.extend_from_slice(&1u16.to_be_bytes());
    t.extend_from_slice(script);
    u16s(&mut t, &[8, 4, 0, 0, 0xFFFF, 1, 0]);
    t.extend_from_slice(&1u16.to_be_bytes());
    t.extend_from_slice(feature);
    u16s(&mut t, &[8, 0, 1, 0]);
    u16s(&mut t, &[1, 4]);
    let n = subtables.len();
    u16s(&mut t, &[extension.unwrap_or(kind), flag, n as u16]);
    let mut at = 6 + 2 * n;
    let mut body = Vec::new();
    for s in subtables {
        u16s(&mut t, &[at as u16]);
        if extension.is_some() {
            u16s(&mut body, &[1, kind]);
            u32s(&mut body, &[8]);
        }
        body.extend(s);
        at = 6 + 2 * n + body.len();
    }
    t.extend(body);
    t
}

/// A ligature substitution subtable: each entry is the components and the ligature glyph.
pub(crate) fn liga(ligatures: &[(&[u16], u16)]) -> Vec<u8> {
    let mut firsts: Vec<u16> = ligatures.iter().map(|l| l.0[0]).collect();
    firsts.sort();
    firsts.dedup();
    let mut sets = Vec::new();
    let mut set_offsets = Vec::new();
    let head = 6 + 2 * firsts.len();
    for &f in &firsts {
        set_offsets.push((head + sets.len()) as u16);
        let ligs: Vec<_> = ligatures.iter().filter(|l| l.0[0] == f).collect();
        let mut set = Vec::new();
        u16s(&mut set, &[ligs.len() as u16]);
        let mut body = Vec::new();
        for (comps, glyph) in &ligs {
            u16s(&mut set, &[(2 + 2 * ligs.len() + body.len()) as u16]);
            u16s(&mut body, &[*glyph, comps.len() as u16]);
            u16s(&mut body, &comps[1..]);
        }
        set.extend(body);
        sets.extend(set);
    }
    let mut t = Vec::new();
    u16s(
        &mut t,
        &[1, (head + sets.len()) as u16, firsts.len() as u16],
    );
    u16s(&mut t, &set_offsets);
    t.extend(sets);
    t.extend(coverage(&firsts));
    t
}

/// A pair adjustment subtable in format 1 adjusting the first glyph's advance: (first, second, value).
pub(crate) fn pair1(pairs: &[(u16, u16, i16)]) -> Vec<u8> {
    let mut firsts: Vec<u16> = pairs.iter().map(|p| p.0).collect();
    firsts.sort();
    firsts.dedup();
    let head = 10 + 2 * firsts.len();
    let (mut offsets, mut sets) = (Vec::new(), Vec::new());
    for &f in &firsts {
        offsets.push((head + sets.len()) as u16);
        let mut ps: Vec<_> = pairs.iter().filter(|p| p.0 == f).collect();
        ps.sort_by_key(|p| p.1);
        u16s(&mut sets, &[ps.len() as u16]);
        for p in ps {
            u16s(&mut sets, &[p.1, p.2 as u16]);
        }
    }
    let mut t = Vec::new();
    u16s(
        &mut t,
        &[1, (head + sets.len()) as u16, 4, 0, firsts.len() as u16],
    );
    u16s(&mut t, &offsets);
    t.extend(sets);
    t.extend(coverage(&firsts));
    t
}

/// A pair adjustment subtable in format 2: glyph classes (format 1 class definitions from glyph 0) of the
/// first and second glyphs, and the first glyph's advance adjustment for each pair of classes.
pub(crate) fn pair2(first: &[u16], second: &[u16], values: &[&[i16]]) -> Vec<u8> {
    let classdef = |c: &[u16]| {
        let mut t = Vec::new();
        u16s(&mut t, &[1, 0, c.len() as u16]);
        u16s(&mut t, c);
        t
    };
    let covered: Vec<u16> = (0..first.len() as u16)
        .filter(|&g| first[g as usize] != 0)
        .collect();
    let (n1, n2) = (values.len(), values[0].len());
    let records = 16 + 2 * n1 * n2;
    let (cov, cd1, cd2) = (coverage(&covered), classdef(first), classdef(second));
    let mut t = Vec::new();
    u16s(&mut t, &[2, records as u16, 4, 0]);
    u16s(
        &mut t,
        &[
            (records + cov.len()) as u16,
            (records + cov.len() + cd1.len()) as u16,
        ],
    );
    u16s(&mut t, &[n1 as u16, n2 as u16]);
    for row in values {
        u16s(&mut t, &row.iter().map(|&v| v as u16).collect::<Vec<_>>());
    }
    t.extend(cov);
    t.extend(cd1);
    t.extend(cd2);
    t
}

/// A Windows `kern` table with one horizontal format 0 subtable.
pub(crate) fn kern(pairs: &[(u16, u16, i16)]) -> Vec<u8> {
    let mut ps = pairs.to_vec();
    ps.sort();
    let mut t = Vec::new();
    u16s(
        &mut t,
        &[
            0,
            1,
            0,
            (14 + 6 * ps.len()) as u16,
            1,
            ps.len() as u16,
            0,
            0,
            0,
        ],
    );
    for (a, b, v) in ps {
        u16s(&mut t, &[a, b, v as u16]);
    }
    t
}
