//! The dictionaries a stream's constructor reads: the underlying source
//! or sink, whose methods are callbacks, and the queuing strategy, as
//! Web IDL converts them, members in the order of their names.

use madcawl_js::{Engine, ErrorKind, Owned};

use crate::convert::{Thrown, plain, throw};
use crate::dict::{dictionary, member};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};
use crate::stream_react::Step;

/// The methods of an underlying source or sink, by the names asked for.
pub(crate) struct Methods<E: Engine> {
    pub found: Vec<Option<Owned<E::Value>>>,
}

impl<E: Engine> Methods<E> {
    pub(crate) fn take(&mut self, i: usize) -> Option<Owned<E::Value>> {
        self.found[i].take()
    }

    pub(crate) fn release(self, e: &mut E) {
        for v in self.found.into_iter().flatten() {
            e.release(v);
        }
    }
}

/// The underlying source or sink `v` (undefined or null for none): each
/// of `names` a function or left out; the member `type` (read in its
/// place among them) given back as a string.
pub(crate) fn methods<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value, names: &[&str], what: &str) -> Result<(Methods<E>, Option<String>), Thrown> {
    let dict = dictionary(e, v, what)?;
    let mut out = Methods { found: Vec::new() };
    let mut ty = None;
    let Some(d) = dict else {
        out.found.resize_with(names.len(), || None);
        return Ok((out, None));
    };
    for &name in names {
        let got = match member(e, h, d, name) {
            Ok(g) => g,
            Err(t) => {
                out.release(e);
                return Err(t);
            }
        };
        if name == "type" {
            out.found.push(None);
            if let Some(t) = got {
                let s = e.to_string(h, t.get());
                e.release(t);
                let Some(s) = s else {
                    out.release(e);
                    return Err(Thrown);
                };
                let mut b = Vec::new();
                s.write_wtf8(&mut b);
                ty = Some(String::from_utf8_lossy(&b).into_owned());
            }
            continue;
        }
        if let Some(f) = &got
            && !e.is_callable(f.get())
            && name != "autoAllocateChunkSize"
        {
            let f = got.expect("checked");
            e.release(f);
            out.release(e);
            return Err(throw(e, ErrorKind::Type, &format!("{what}'s {name} is not a function")));
        }
        out.found.push(got);
    }
    Ok((out, ty))
}

/// A queuing strategy converted: its high water mark, if given, and
/// its size function.
type Strategy<E> = (Option<f64>, Option<Owned<<E as Engine>::Value>>);

/// A queuing strategy converted; the mark is checked later
/// (`high_water_mark`).
pub(crate) fn strategy<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<Strategy<E>, Thrown> {
    let Some(d) = dictionary(e, v, "the queuing strategy")? else { return Ok((None, None)) };
    let hwm = match member(e, h, d, "highWaterMark")? {
        Some(m) => {
            let n = e.to_number(h, m.get());
            e.release(m);
            Some(n.ok_or(Thrown)?)
        }
        None => None,
    };
    let size = member(e, h, d, "size")?;
    if let Some(s) = &size
        && !e.is_callable(s.get())
    {
        let s = size.expect("checked");
        e.release(s);
        return Err(throw(e, ErrorKind::Type, "the queuing strategy's size is not a function"));
    }
    Ok((hwm, size))
}

/// ExtractHighWaterMark: `default` when left out; NaN or negative throws.
pub(crate) fn high_water_mark<E: Engine>(e: &mut E, hwm: Option<f64>, default: f64) -> Result<f64, Thrown> {
    match hwm {
        None => Ok(default),
        Some(n) if n.is_nan() || n < 0.0 => Err(throw(e, ErrorKind::Range, "the high water mark is not a non-negative number")),
        Some(n) => Ok(n),
    }
}

/// An underlying source or sink argument: undefined is none, and what
/// is not an object is refused.
pub(crate) fn underlying<E: Engine>(e: &mut E, v: E::Value, what: &str) -> Result<E::Value, Thrown> {
    if v == E::undefined() || crate::dict::is_object(e, v) {
        return Ok(v);
    }
    Err(throw(e, ErrorKind::Type, &format!("{what} is not an object")))
}

/// What a stream's constructor read of its arguments: the underlying
/// source or sink, its methods by their place among the names asked
/// for, the high water mark and the size function.
pub(crate) struct Parts<E: Engine> {
    pub under: E::Value,
    pub methods: Methods<E>,
    pub hwm: f64,
    pub size: Option<Owned<E::Value>>,
}

/// The underlying source or sink `v` (called `what`) and `strategy`, read
/// as a stream's constructor reads them; `ty` refuses a `type` member,
/// with what to throw.
pub(crate) fn parts<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    (v, strategy): (E::Value, E::Value),
    names: &[&str],
    what: &str,
    ty: fn(Option<&str>) -> Option<(ErrorKind, &'static str)>,
) -> Result<Parts<E>, Thrown> {
    let under = underlying(e, v, what)?;
    let (hwm, size) = self::strategy(e, h, strategy)?;
    let checked = methods(e, h, under, names, what).and_then(|(m, t)| {
        let hwm = match ty(t.as_deref()) {
            Some((kind, why)) => Err(throw(e, kind, why)),
            None => high_water_mark(e, hwm, 1.0),
        };
        match hwm {
            Ok(n) => Ok((m, n)),
            Err(t) => {
                m.release(e);
                Err(t)
            }
        }
    });
    match checked {
        Ok((methods, hwm)) => Ok(Parts { under, methods, hwm, size }),
        Err(t) => {
            size.into_iter().for_each(|s| e.release(s));
            Err(t)
        }
    }
}

/// How a stream is set up from its parts: its side data and member
/// count, its controller's, the stream's slots for the underlying object
/// and the controller's wrapper, and its algorithms' slots with their
/// values.
pub(crate) struct SetUp<E: Engine> {
    pub stream: (SideData, usize),
    pub controller: SideData,
    pub slots: (usize, usize),
    pub members: Vec<(usize, Option<Owned<E::Value>>)>,
    pub step: Step,
}

impl<E: Engine> DomHost<E> {
    /// Make the stream and its controller of `realm`, tie them, keep the
    /// members, let `link` finish the stream's own state, then call
    /// `start` on the underlying object with the controller; what start
    /// throws is thrown, and its promise moves `step` on.
    pub(crate) fn set_up_stream(
        &mut self,
        e: &mut E,
        realm: E::Realm,
        under: E::Value,
        set: SetUp<E>,
        start: Option<Owned<E::Value>>,
        link: impl FnOnce(&mut Self, &mut E, SideRef, SideRef),
    ) -> Result<SideRef, Thrown> {
        let (s, sw) = self.new_stream_object(e, realm, set.stream.0, set.stream.1);
        let (c, cw) = self.new_stream_object(e, realm, set.controller, 1);
        self.put_slot(e, c, 0, sw.get());
        self.put_slot(e, s, set.slots.1, cw.get());
        if under != E::undefined() {
            self.put_slot(e, s, set.slots.0, under);
        }
        for (i, v) in set.members.into_iter().filter_map(|(i, v)| v.map(|v| (i, v))) {
            self.put_slot(e, s, i, v.get());
            e.release(v);
        }
        link(self, e, s, c);
        let outcome = match start {
            Some(f) => {
                let r = self.call_script(e, f.get(), under, &[cw.get()]);
                e.release(f);
                r
            }
            None => Ok(Ok(plain::<E>(E::undefined()))),
        };
        e.release(cw);
        e.release(sw);
        match outcome? {
            Ok(v) => self.react(e, (Some(s), 0), set.step, Ok(v), None)?,
            Err(x) => return Err(Thrown::rethrow(e, x)),
        }
        Ok(s)
    }
}
