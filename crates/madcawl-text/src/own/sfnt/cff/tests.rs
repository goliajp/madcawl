//! CFF and CFF2 tables written here operator by operator, malformed ones among them, and the CFF fonts a
//! stock macOS has.

use super::Cff;
use crate::own::sfnt::Bytes;
use crate::own::sfnt::tests::{Count, Path};

fn int(v: i32) -> Vec<u8> {
    let mut o = vec![29];
    o.extend_from_slice(&v.to_be_bytes());
    o
}

/// A charstring number.
fn n(v: i32) -> Vec<u8> {
    let mut o = vec![28];
    o.extend_from_slice(&(v as i16).to_be_bytes());
    o
}

/// A charstring of numbers and operators (`op(x)`), in order.
fn cs(parts: &[Vec<u8>]) -> Vec<u8> {
    parts.concat()
}

fn op(code: u16) -> Vec<u8> {
    if code >= 1200 {
        vec![12, (code - 1200) as u8]
    } else {
        vec![code as u8]
    }
}

fn index(objs: &[Vec<u8>], cff2: bool) -> Vec<u8> {
    let mut o = if cff2 {
        (objs.len() as u32).to_be_bytes().to_vec()
    } else {
        (objs.len() as u16).to_be_bytes().to_vec()
    };
    if objs.is_empty() {
        return o;
    }
    o.push(4);
    let mut at = 1u32;
    o.extend_from_slice(&at.to_be_bytes());
    for x in objs {
        at += x.len() as u32;
        o.extend_from_slice(&at.to_be_bytes());
    }
    for x in objs {
        o.extend_from_slice(x);
    }
    o
}

// a Private DICT whose local subroutines (if any) follow it, and the INDEX of them
fn private(subrs: &[Vec<u8>], cff2: bool, extra: &[u8]) -> Vec<u8> {
    let mut d = extra.to_vec();
    if subrs.is_empty() {
        return d;
    }
    let len = d.len() as i32 + 6;
    d.extend(int(len));
    d.push(19);
    d.extend(index(subrs, cff2));
    d
}

/// The font DICTs of a CID-keyed or CFF2 font: the local subroutines of each, and FDSelect.
pub(crate) struct Cid<'a> {
    pub fds: &'a [&'a [Vec<u8>]],
    pub select: Vec<u8>,
}

/// A `CFF ` table (`cff2` false) or a `CFF2` one of `glyphs`, with global and local subroutines; a CFF2
/// table gets a variation store of one item variation data with `regions` regions.
pub(crate) fn table(
    glyphs: &[Vec<u8>],
    gsubrs: &[Vec<u8>],
    locals: &[Vec<u8>],
    cid: Option<Cid>,
    cff2: bool,
    regions: u16,
) -> Vec<u8> {
    let single = [locals];
    let cid = cid.unwrap_or(Cid {
        fds: &single,
        select: Vec::new(),
    });
    let layout = |top_len: usize, offsets: [i32; 5]| -> Vec<u8> {
        let [charstrings, privates, fd_array, fd_select, vstore] = offsets;
        let mut top = Vec::new();
        top.extend(int(charstrings));
        top.extend(op(17));
        if cff2 || !cid.select.is_empty() {
            if !cff2 {
                top.extend([int(0), int(0), int(0), op(1230)].concat());
            }
            top.extend([int(fd_array), op(1236)].concat());
            if !cid.select.is_empty() {
                top.extend([int(fd_select), op(1237)].concat());
            }
            if cff2 {
                top.extend([int(vstore), op(24)].concat());
            }
        } else {
            let plen = if cid.fds[0].is_empty() { 0 } else { 6 };
            top.extend([int(plen), int(privates), op(18)].concat());
        }
        let mut o;
        if cff2 {
            o = vec![2, 0, 5];
            o.extend_from_slice(&(top_len as u16).to_be_bytes());
            o.extend(&top);
        } else {
            o = vec![1, 0, 4, 4];
            o.extend(index(&[b"T".to_vec()], false));
            o.extend(index(&[top], false));
            o.extend(index(&[], false));
        }
        o.extend(index(gsubrs, cff2));
        o
    };
    let probe = layout(0, [0; 5]);
    let top_len = if cff2 {
        probe.len() - 5 - index(gsubrs, true).len()
    } else {
        0
    };
    let head = layout(top_len, [0; 5]).len();
    let charstrings = index(glyphs, cff2);
    let mut body = charstrings.clone();
    let privates = head + body.len();
    let mut dicts = Vec::new();
    for subrs in cid.fds {
        let at = head + body.len();
        let p = private(subrs, cff2, &[]);
        let plen = if subrs.is_empty() { 0 } else { 6 };
        dicts.push([int(plen), int(at as i32), op(18)].concat());
        body.extend(p);
    }
    let fd_array = head + body.len();
    body.extend(index(&dicts, cff2));
    let fd_select = head + body.len();
    body.extend(&cid.select);
    let vstore = head + body.len();
    // length, format, region list offset, one data at offset 12: item count, word count, region count
    body.extend([0, 18, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 12, 0, 0, 0, 0]);
    body.extend(regions.to_be_bytes());
    let mut o = layout(
        top_len,
        [
            head as i32,
            privates as i32,
            fd_array as i32,
            fd_select as i32,
            vstore as i32,
        ],
    );
    assert_eq!(o.len(), head);
    o.extend(body);
    o
}

fn draw(t: &[u8], cff2: bool, gid: u32) -> (bool, Vec<String>) {
    let c = Cff::read(Bytes(t), cff2).expect("table");
    let mut p = Path::default();
    let ok = c.outline(Bytes(t), gid, &mut p);
    (ok, p.0)
}

#[test]
fn draws_lines_and_curves_with_the_width_dropped() {
    let glyph = cs(&[
        // width, then a move to (10, 20)
        n(500),
        n(10),
        n(20),
        op(21),
        n(100),
        op(6),
        n(5),
        n(10),
        n(15),
        n(20),
        op(31),
        op(14),
    ]);
    let t = table(&[cs(&[op(14)]), glyph], &[], &[], None, false, 0);
    assert_eq!(
        draw(&t, false, 1),
        (
            true,
            vec![
                "M10 20".into(),
                "L110 20".into(),
                "C115 20 125 35 125 55".into(),
                "L10 20".into(),
                "Z".into()
            ]
        )
    );
    assert_eq!(draw(&t, false, 0), (true, Vec::new()));
    assert!(!draw(&t, false, 2).0);
}

#[test]
fn hint_masks_are_skipped_by_the_stems_counted() {
    // three stems, so the mask is one byte; it holds 21 (rmoveto) that must not be read as an operator
    let glyph = cs(&[
        n(0),
        n(10),
        n(20),
        n(10),
        op(1),
        n(40),
        n(10),
        op(23),
        op(19),
        vec![21],
        n(1),
        n(2),
        op(21),
        n(3),
        n(4),
        op(5),
        op(14),
    ]);
    let t = table(&[glyph], &[], &[], None, false, 0);
    assert_eq!(
        draw(&t, false, 0).1,
        ["M1 2", "L4 6", "L1 2", "Z"].map(String::from)
    );
}

#[test]
fn calls_local_and_global_subroutines_with_their_bias() {
    let local = cs(&[n(7), n(8), op(5), op(11)]);
    let global = cs(&[n(1), n(1), op(21), n(-107), op(10), op(11)]);
    let glyph = cs(&[n(-107), op(29), op(14)]);
    let t = table(&[glyph], &[global], &[local], None, false, 0);
    assert_eq!(
        draw(&t, false, 0).1,
        ["M1 1", "L8 9", "L1 1", "Z"].map(String::from)
    );
}

#[test]
fn flex_operators_draw_two_curves() {
    let glyph = cs(&[
        n(0),
        n(0),
        op(21),
        n(1),
        n(2),
        n(3),
        n(4),
        n(5),
        n(6),
        n(7),
        op(1234),
        op(14),
    ]);
    let t = table(&[glyph], &[], &[], None, false, 0);
    assert_eq!(
        draw(&t, false, 0).1[1..3],
        ["C1 0 3 3 7 3", "C12 3 18 0 25 0"].map(String::from)
    );
}

#[test]
fn a_cid_font_picks_the_local_subroutines_of_each_glyphs_font_dict() {
    let a: &[Vec<u8>] = &[cs(&[n(1), n(0), op(5), op(11)])];
    let b: &[Vec<u8>] = &[cs(&[n(0), n(1), op(5), op(11)])];
    let glyph = cs(&[n(0), n(0), op(21), n(-107), op(10), op(14)]);
    // format 3: two ranges, glyph 0 in font DICT 1 and glyphs 1.. in 0, sentinel 3
    let select = vec![3, 0, 2, 0, 0, 1, 0, 1, 0, 0, 3];
    let cid = Cid {
        fds: &[a, b],
        select,
    };
    let t = table(
        &[glyph.clone(), glyph.clone(), glyph],
        &[],
        &[],
        Some(cid),
        false,
        0,
    );
    assert_eq!(draw(&t, false, 0).1[1], "L0 1");
    assert_eq!(draw(&t, false, 1).1[1], "L1 0");
    // past the sentinel
    assert!(!draw(&t, false, 3).0);
}

#[test]
fn cff2_blend_keeps_the_default_values() {
    // two values with two regions each: 10 and 20 kept, the four deltas dropped
    let glyph = cs(&[
        n(10),
        n(20),
        n(1),
        n(2),
        n(3),
        n(4),
        n(2),
        op(16),
        op(21),
        n(5),
        n(5),
        op(5),
    ]);
    let none: &[Vec<u8>] = &[];
    let cid = Cid {
        fds: &[none],
        select: Vec::new(),
    };
    let t = table(&[glyph], &[], &[], Some(cid), true, 2);
    assert_eq!(
        draw(&t, true, 0),
        (
            true,
            ["M10 20", "L15 25", "L10 20", "Z"]
                .map(String::from)
                .to_vec()
        )
    );
}

#[test]
fn malformed_charstrings_stop() {
    let t = |glyph: Vec<u8>, locals: &[Vec<u8>]| table(&[glyph], &[], locals, None, false, 0);
    // a subroutine that calls itself stops at depth 10
    let me = cs(&[n(-107), op(10)]);
    assert!(!draw(&t(me.clone(), &[me]), false, 0).0);
    // 49 operands overflow the stack
    let deep = cs(&[vec![139; 49], op(14)]);
    assert!(!draw(&t(deep, &[]), false, 0).0);
    // a line before any move, a division by zero, random, and an accent
    for g in [
        cs(&[n(1), n(1), op(5), op(14)]),
        cs(&[n(1), n(0), op(1212), op(14)]),
        cs(&[op(1223), op(14)]),
        cs(&[n(0), n(0), n(0), n(65), n(97), op(14)]),
    ] {
        assert!(!draw(&t(g, &[]), false, 0).0);
    }
    // a truncated charstrings INDEX reads as no table
    let whole = t(cs(&[op(14)]), &[]);
    let end = Cff::read(Bytes(&whole), false)
        .expect("table")
        .charstrings
        .end;
    assert!(Cff::read(Bytes(&whole[..end - 1]), false).is_none());
}

#[test]
fn subroutines_calling_each_other_many_times_over_stop_at_the_operator_limit() {
    // subroutine k calls k + 1 eight times, eight deep: 8^8 calls, far past 65536 operators though well
    // within the nesting limit
    let mut subrs = Vec::new();
    for k in 0..8 {
        let call = cs(&[n(k + 1 - 107), op(10)]);
        let mut body = vec![call; 8].concat();
        body.extend(op(11));
        subrs.push(body);
    }
    subrs.push(cs(&[op(11)]));
    let glyph = cs(&[n(0), n(0), op(21), n(-107), op(10), op(14)]);
    let t = table(&[glyph], &[], &subrs, None, false, 0);
    let c = Cff::read(Bytes(&t), false).expect("table");
    let mut count = Count::default();
    assert!(!c.outline(Bytes(&t), 0, &mut count));
}

/// The CFF fonts of a stock macOS: every glyph of every face must outline (or fail without a panic), and
/// almost all must outline.
#[cfg(target_os = "macos")]
#[test]
fn every_glyph_of_the_system_cff_fonts_outlines() {
    use crate::own::Fonts;
    let mut fonts = Fonts::new();
    for f in [
        "/System/Library/Fonts/Supplemental/STIXGeneral.otf",
        "/System/Library/Fonts/Supplemental/STIXTwoMath.otf",
        "/System/Library/Fonts/Supplemental/NotoSansJavanese-Regular.otf",
        "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
        "/System/Library/Fonts/ヒラギノ明朝 ProN.ttc",
        "/System/Library/Fonts/AppleSDGothicNeo.ttc",
        "/System/Library/Fonts/SFIndia.ttc",
    ] {
        fonts.add_file(std::path::Path::new(f)).expect(f);
    }
    let (mut faces, mut cff2, mut glyphs, mut failed, mut segments) = (0, 0, 0u64, 0u64, 0u64);
    for f in &fonts.faces {
        let Some(c) = &f.cff else { continue };
        faces += 1;
        cff2 += usize::from(c.cff2);
        for g in 0..c.num_glyphs().min(u16::MAX as u32) {
            let mut count = Count::default();
            glyphs += 1;
            if f.outline(g as u16, &mut count) {
                segments += count.0;
            } else {
                failed += 1;
                if failed < 10 {
                    println!("{} glyph {g} failed", f.names.postscript);
                }
            }
        }
    }
    println!(
        "{faces} CFF faces ({cff2} CFF2): {glyphs} glyphs, {failed} failed, {segments} segments"
    );
    assert!(faces >= 10 && cff2 >= 1, "{faces} faces, {cff2} CFF2");
    assert_eq!(failed, 0);
}
