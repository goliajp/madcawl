//! Layer A, box geometry, and where comparing stops: the first fragment of a paragraph that is excluded or
//! breaks into lines differently.

use std::collections::HashMap;

use super::Lines;
use crate::model::{HEIGHT_BY_CONTENT, Kind, NONE, Page, Rec, WIDTH_BY_CONTENT};

/// Where comparing stops: the index of the first fragment not compared, the top of it or, for a paragraph,
/// of the box its lines are in (the smaller of the two sides), CSS px, and why it stops there.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub index: usize,
    pub y: f32,
    /// Why its paragraph is excluded; `None` when it is cut for another reason
    pub excluded: Option<String>,
    /// Its paragraph breaks into lines differently
    pub breaks: bool,
    /// Its paragraph is an image's alternative text
    pub alt: bool,
}

// per paragraph, its text runs: (line of the paragraph, node, first segment, segments)
fn breaks(p: &Page) -> HashMap<u32, Vec<(u32, u32, u32, u32)>> {
    let mut line_no: HashMap<u32, u32> = HashMap::new();
    let mut out: HashMap<u32, Vec<_>> = HashMap::new();
    for r in &p.recs {
        if r.para == NONE {
            continue;
        }
        match r.kind {
            Kind::Line => *line_no.entry(r.para).or_default() += 1,
            Kind::Text => {
                let line = line_no.get(&r.para).copied().unwrap_or(0);
                out.entry(r.para)
                    .or_default()
                    .push((line, r.node, r.segs.0, r.segs.1));
            }
            Kind::Box => {}
        }
    }
    out
}

// why paragraph `id` is excluded, comparing the faces and glyphs of the two sides
fn exclusion(own: &Page, reference: &Page, id: u32) -> Option<String> {
    let find = |p: &Page| p.paras.iter().find(|q| q.id == id).cloned();
    match (find(own), find(reference)) {
        (Some(o), Some(r)) if o.faces != r.faces => {
            Some(format!("faces own [{}] reference [{}]", o.faces, r.faces))
        }
        (Some(o), Some(r)) if o.glyphs != r.glyphs => {
            Some(format!("glyph ids differ in [{}]", o.faces))
        }
        (Some(_), Some(_)) => None,
        // no glyphs on either side: nothing drawn to differ
        (None, None) => None,
        _ => Some("a paragraph only one side has glyphs in".to_owned()),
    }
}

/// The first fragment, in tree order, at which the two sides stop being comparable: one of an excluded
/// paragraph or of one that breaks differently, or one where the two fragment lists stop matching in
/// kind and node. `None` when the lists match to the end with no such paragraph.
pub fn cut(own: &Page, reference: &Page) -> Option<Cut> {
    let (bo, br) = (breaks(own), breaks(reference));
    let mut state: HashMap<u32, (Option<String>, bool)> = HashMap::new();
    let n = own.recs.len().max(reference.recs.len());
    for i in 0..n {
        let (o, r) = (own.recs.get(i), reference.recs.get(i));
        let top = o
            .iter()
            .chain(r.iter())
            .map(|x| x.rect[1])
            .fold(f32::INFINITY, f32::min);
        for x in [o, r].into_iter().flatten() {
            let para = x.para;
            if para == NONE {
                continue;
            }
            let (excluded, differ) = state
                .entry(para)
                .or_insert_with(|| {
                    let ex = exclusion(own, reference, para);
                    let differ = bo.get(&para) != br.get(&para);
                    (ex, differ)
                })
                .clone();
            if excluded.is_some() || differ {
                // an image's alternative text sizes its box, which moves what follows it on its line;
                // the line's text runs come before its atomic inlines in the walk, so the cut is at the
                // line
                let i = [&own.recs, &reference.recs]
                    .into_iter()
                    .map(|recs| line_of(recs, i))
                    .fold(i, usize::min);
                let top = [own.recs.get(i), reference.recs.get(i)]
                    .into_iter()
                    .flatten()
                    .map(|x| x.rect[1])
                    .fold(f32::INFINITY, f32::min);
                // the box the paragraph's lines are in can be drawn higher than its first line: its
                // borders and backgrounds, and inline boxes reaching above the line
                let holder = [&own.recs, &reference.recs]
                    .into_iter()
                    .filter_map(|recs| ancestors(recs, i).last().map(|&k| recs[k].rect[1]))
                    .fold(top, f32::min);
                return Some(Cut {
                    index: i,
                    y: holder,
                    excluded,
                    breaks: differ,
                    alt: x.kind == Kind::Box,
                });
            }
        }
        let matches = match (o, r) {
            (Some(o), Some(r)) => o.kind == r.kind && o.node == r.node,
            _ => false,
        };
        if !matches {
            return Some(Cut {
                index: i,
                y: top,
                excluded: None,
                breaks: false,
                alt: false,
            });
        }
    }
    None
}

// for a box with a paragraph of its own (an image's alternative text), the line it is on; else `index`
fn line_of(recs: &[Rec], index: usize) -> usize {
    match recs.get(index) {
        Some(r) if r.kind == Kind::Box && r.para != NONE => ancestors(recs, index)
            .into_iter()
            .rev()
            .find(|&k| recs[k].kind == Kind::Line)
            .unwrap_or(index),
        _ => index,
    }
}

// the fragments the one at `index` lies in, by the depths of the walk
fn ancestors(recs: &[Rec], index: usize) -> Vec<usize> {
    let Some(target) = recs.get(index) else {
        return Vec::new();
    };
    let mut stack: Vec<usize> = Vec::new();
    for (i, r) in recs[..index].iter().enumerate() {
        stack.truncate(r.depth as usize);
        stack.push(i);
    }
    stack.truncate(target.depth as usize);
    stack
}

fn describe(r: &Rec) -> String {
    let kind = match r.kind {
        Kind::Box => "box",
        Kind::Line => "line",
        Kind::Text => "text",
    };
    let node = if r.node == NONE {
        "-".to_owned()
    } else {
        r.node.to_string()
    };
    format!("{kind} of node {node}")
}

/// The first row B and C do not compare when comparing stops at `cut`, CSS px: the cut's top, or higher, the
/// top of a fragment holding the cut whose width its content decides (a float, an inline block, a table
/// cell, shrinking to fit an excluded paragraph) and whose left or right edge moves by more than the line
/// allows: its borders and backgrounds above the cut, and what is placed beside it, move with it. Whether
/// it is raised so is returned as well.
pub(super) fn first_row(own: &Page, reference: &Page, cut: &Cut, lines: &Lines) -> (f32, bool) {
    let mut holders = ancestors(&own.recs, cut.index);
    holders.extend(ancestors(&reference.recs, cut.index));
    let mut top = cut.y;
    for i in holders {
        let (Some(o), Some(r)) = (own.recs.get(i), reference.recs.get(i)) else {
            continue;
        };
        if (o.fit | r.fit) & WIDTH_BY_CONTENT == 0 {
            continue;
        }
        let moved = (o.rect[0] - r.rect[0]).abs() > lines.edge
            || (o.rect[0] + o.rect[2] - r.rect[0] - r.rect[2]).abs() > lines.edge;
        if moved {
            top = top.min(o.rect[1]).min(r.rect[1]);
        }
    }
    (top, top < cut.y)
}

/// A's verdict: the first box that moves by more than the line allows, if any, as words; and whether an
/// edge left out (see [`boxes`]) moves by more: the right or the bottom edge of a fragment holding the
/// cut, and one below the cut's top.
pub(super) struct Boxes {
    pub failure: Option<String>,
    pub held_right: bool,
    pub held_bottom: bool,
    pub beside: bool,
}

/// The first box that moves by more than the line allows, if any, as words. Before the cut, what is sized
/// or placed by what lies past it is not compared: of the fragments holding the cut, the right edge of
/// one whose width its content decides and the bottom edge of one whose height it does; and, as B and C
/// compare no row below the cut's top, the top and bottom edges of a fragment whose top lies below it on
/// both sides (in a table cell beside the cut one, aligned to its row's baseline) and the bottom edge of
/// one whose height its content decides reaching below it on both.
pub(super) fn boxes(own: &Page, reference: &Page, cut: Option<&Cut>, lines: &Lines) -> Boxes {
    let mut left_out = [false; 3];
    let failure = first_moved(own, reference, cut, lines, &mut left_out);
    Boxes {
        failure,
        held_right: left_out[0],
        held_bottom: left_out[1],
        beside: left_out[2],
    }
}

fn first_moved(
    own: &Page,
    reference: &Page,
    cut: Option<&Cut>,
    lines: &Lines,
    left_out: &mut [bool; 3],
) -> Option<String> {
    let end = cut.map_or(own.recs.len(), |c| c.index);
    if let Some(c) = cut
        && c.excluded.is_none()
        && !c.breaks
    {
        let (o, r) = (own.recs.get(c.index), reference.recs.get(c.index));
        let side = |x: Option<&Rec>| x.map_or("nothing".to_owned(), describe);
        return Some(format!(
            "fragment {} is {} in own and {} in the reference",
            c.index,
            side(o),
            side(r)
        ));
    }
    let mut holders = cut.map_or(Vec::new(), |c| {
        let mut v = ancestors(&own.recs, c.index);
        v.extend(ancestors(&reference.recs, c.index));
        v
    });
    holders.sort_unstable();
    for i in 0..end {
        let (o, r) = (&own.recs[i], &reference.recs[i]);
        let edges = |x: &Rec| {
            [
                x.rect[0],
                x.rect[1],
                x.rect[0] + x.rect[2],
                x.rect[1] + x.rect[3],
            ]
        };
        let (eo, er) = (edges(o), edges(r));
        // a fragment holding where comparing stopped is sized by what lies past it where its content
        // decides its size; one lying below its top, in the rows B and C do not compare, is placed
        // beside it (a table cell in its row), and the bottom of one reaching below its top is sized
        // with it when its content decides its height
        let holder = holders.binary_search(&i).is_ok();
        let fit = o.fit | r.fit;
        let held = [
            holder && fit & WIDTH_BY_CONTENT != 0,
            holder && fit & HEIGHT_BY_CONTENT != 0,
        ];
        let row = cut.map_or(f32::INFINITY, |c| c.y);
        let (under, reaching) = (eo[1].min(er[1]) > row, eo[3].min(er[3]) > row);
        for k in 0..4 {
            let d = (eo[k] - er[k]).abs();
            if k >= 2 && held[k - 2] {
                left_out[k - 2] |= d > lines.edge;
                continue;
            }
            if !holder
                && (under && k % 2 == 1 || reaching && k == 3 && fit & HEIGHT_BY_CONTENT != 0)
            {
                left_out[2] |= d > lines.edge;
                continue;
            }
            if d > lines.edge {
                const EDGE: [&str; 4] = ["left", "top", "right", "bottom"];
                return Some(format!(
                    "{} (fragment {i}): {} edge own {} reference {}",
                    describe(o),
                    EDGE[k],
                    eo[k],
                    er[k]
                ));
            }
        }
    }
    if cut.is_none() && (own.height - reference.height).abs() > lines.edge {
        return Some(format!(
            "page height own {} reference {}",
            own.height, reference.height
        ));
    }
    None
}
