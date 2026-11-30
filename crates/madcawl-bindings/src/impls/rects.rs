//! Geometry Interfaces' DOMRectReadOnly, DOMRect and DOMRectList: plain
//! numbers in a side object, a DOMRect's writable. Their edges follow
//! the standard's min and max, which a NaN coordinate makes NaN.

use madcawl_js::{Engine, Key, ValueKind};
use madcawl_str::DomString;

use crate::convert::{Any, Thrown};
use crate::event::{Held, Target};
use crate::geometry::Px;
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

pub(crate) struct RectData {
    pub r: Px,
    /// A DOMRect, not a DOMRectReadOnly
    pub writable: bool,
}

impl RectData {
    pub(crate) fn class<E: Engine>(&self) -> &'static madcawl_js::ClassDef<E, DomHost<E>> {
        match self.writable {
            true => &crate::generated::DOMRectClass::<E>::DEF,
            false => &crate::generated::DOMRectReadOnlyClass::<E>::DEF,
        }
    }
}

impl<E: Engine> DomHost<E> {
    /// A new DOMRect (`writable`) or DOMRectReadOnly of `r`.
    pub(crate) fn new_rect(&mut self, r: Px, writable: bool) -> SideRef {
        self.sides.add(SideData::Rect(Box::new(RectData { r, writable })))
    }

    fn rect(&self, r: SideRef) -> Px {
        match &self.sides.get(r).data {
            SideData::Rect(d) => d.r,
            _ => unreachable!("a rectangle"),
        }
    }

    fn rect_mut(&mut self, r: SideRef) -> &mut Px {
        match &mut self.sides.get_mut(r).data {
            SideData::Rect(d) => &mut d.r,
            _ => unreachable!("a rectangle"),
        }
    }

    /// A new DOMRectList of new DOMRects of `rects`, each held by it.
    pub(crate) fn new_rect_list(&mut self, rects: &[Px]) -> SideRef {
        let held = rects.iter().map(|&r| {
            let s = self.new_rect(r, true);
            self.hold_target(Target::Side(s))
        });
        let held = held.collect();
        self.sides.add(SideData::RectList(held))
    }

    fn rect_list(&self, r: SideRef) -> &[Held] {
        match &self.sides.get(r).data {
            SideData::RectList(l) => l,
            _ => unreachable!("a rectangle list"),
        }
    }
}

fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) }
}

fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// An optional unrestricted double defaulting to 0.
fn number<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<f64, Thrown> {
    if e.kind(v) == ValueKind::Undefined {
        return Ok(0.0);
    }
    e.to_number(h, v).ok_or(Thrown)
}

fn make<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: [E::Value; 4], writable: bool) -> Result<SideRef, Thrown> {
    let mut r = [0.0; 4];
    for (i, v) in v.into_iter().enumerate() {
        r[i] = number(e, h, v)?;
    }
    Ok(h.new_rect(r, writable))
}

pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, x: E::Value, y: E::Value, w: E::Value, hh: E::Value) -> Result<SideRef, Thrown> {
    make(e, h, [x, y, w, hh], false)
}

pub(crate) fn new_writable<E: Engine>(e: &mut E, h: &mut DomHost<E>, x: E::Value, y: E::Value, w: E::Value, hh: E::Value) -> Result<SideRef, Thrown> {
    make(e, h, [x, y, w, hh], true)
}

pub(crate) fn x<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    Ok(h.rect(this)[0])
}

pub(crate) fn y<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    Ok(h.rect(this)[1])
}

pub(crate) fn width<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    Ok(h.rect(this)[2])
}

pub(crate) fn height<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    Ok(h.rect(this)[3])
}

pub(crate) fn top<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    let r = h.rect(this);
    Ok(min(r[1], r[1] + r[3]))
}

pub(crate) fn right<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    let r = h.rect(this);
    Ok(max(r[0], r[0] + r[2]))
}

pub(crate) fn bottom<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    let r = h.rect(this);
    Ok(max(r[1], r[1] + r[3]))
}

pub(crate) fn left<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<f64, Thrown> {
    let r = h.rect(this);
    Ok(min(r[0], r[0] + r[2]))
}

pub(crate) fn set_x<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, v: f64) -> Result<(), Thrown> {
    h.rect_mut(this)[0] = v;
    Ok(())
}

pub(crate) fn set_y<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, v: f64) -> Result<(), Thrown> {
    h.rect_mut(this)[1] = v;
    Ok(())
}

pub(crate) fn set_width<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, v: f64) -> Result<(), Thrown> {
    h.rect_mut(this)[2] = v;
    Ok(())
}

pub(crate) fn set_height<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, v: f64) -> Result<(), Thrown> {
    h.rect_mut(this)[3] = v;
    Ok(())
}

/// A plain object of the eight attributes, in the standard's order.
pub(crate) fn to_json<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    let r = h.rect(this);
    let values = [r[0], r[1], r[2], r[3], min(r[1], r[1] + r[3]), max(r[0], r[0] + r[2]), max(r[1], r[1] + r[3]), min(r[0], r[0] + r[2])];
    let names: [&[u8]; 8] = [b"x", b"y", b"width", b"height", b"top", b"right", b"bottom", b"left"];
    let o = e.new_object(h.realm);
    for (name, v) in names.into_iter().zip(values) {
        if !e.set(h, o.get(), Key::Str(&DomString::from_latin1(name)), E::number(v)) {
            e.release(o);
            return Err(Thrown);
        }
    }
    Ok(Any(o))
}

pub(crate) fn length<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<u32, Thrown> {
    Ok(h.rect_list(this).len() as u32)
}

pub(crate) fn item<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef, i: u32) -> Result<Option<SideRef>, Thrown> {
    Ok(h.rect_list(this).get(i as usize).map(|r| match r {
        Held::Side(s) => *s,
        _ => unreachable!("a list of rectangles"),
    }))
}
