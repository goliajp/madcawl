//! User Timing's `performance.measure`: the time between two marks, two
//! times, or a mark and now, as the standard's measure method has it.

use madcawl_js::{Engine, ErrorKind, Owned, ValueKind};
use madcawl_str::DomString;

use super::performance::{buffered, cloned_detail, coarsen, entry, release_with, timestamp, timing_name};
use crate::convert::{Thrown, throw, throw_dom};
use crate::dict::{convert, is_object, member};
use crate::host::DomHost;
use crate::side::SideRef;
use crate::user_timing::{EntryKind, EntryState};

pub(crate) use super::performance_entry::detail;

/// A point of a measure: a mark's name, or a time.
enum Point {
    Name(DomString),
    Time(f64),
}

/// A `(DOMString or DOMHighResTimeStamp)`.
fn point<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<Point, Thrown> {
    if e.kind(v) == ValueKind::Number {
        return timestamp(e, h, v).map(Point::Time);
    }
    e.to_string(h, v).map(Point::Name).ok_or(Thrown)
}

/// The time `p` stands for: a mark's is that of the last buffered mark
/// of the name, and a navigation timing's is unknown but for
/// navigationStart, the time origin.
fn time_of<E: Engine>(e: &mut E, h: &mut DomHost<E>, p: &Point) -> Result<f64, Thrown> {
    match p {
        Point::Time(t) if *t < 0.0 => Err(throw(e, ErrorKind::Type, "a measure's time is negative")),
        Point::Time(t) => Ok(*t),
        Point::Name(n) => match timing_name(n) {
            Some("navigationStart") => Ok(0.0),
            Some(_) => Err(throw_dom(e, h, "InvalidAccessError", "no navigation timing is recorded")),
            None => h.mark_time(n).ok_or_else(|| throw_dom(e, h, "SyntaxError", "no mark of that name")),
        },
    }
}

/// A PerformanceMeasureOptions dictionary.
struct Options<E: Engine> {
    detail: Option<Owned<E::Value>>,
    duration: Option<f64>,
    end: Option<Point>,
    start: Option<Point>,
}

impl<E: Engine> Default for Options<E> {
    fn default() -> Self {
        Options { detail: None, duration: None, end: None, start: None }
    }
}

/// The dictionary `d`'s members, read in the order of their names.
fn options<E: Engine>(e: &mut E, h: &mut DomHost<E>, d: E::Value) -> Result<Options<E>, Thrown> {
    let mut o = Options { detail: member(e, h, d, "detail")?, ..Options::default() };
    let rest = (|| {
        o.duration = convert(e, h, d, "duration", timestamp)?;
        o.end = convert(e, h, d, "end", point)?;
        o.start = convert(e, h, d, "start", point)?;
        Ok(())
    })();
    match rest {
        Ok(()) => Ok(o),
        Err(t) => Err(release_with(e, o.detail, t)),
    }
}

/// What the second argument is: left out, a start mark's name, or the options.
enum StartOr<E: Engine> {
    None,
    Name(DomString),
    Options(Options<E>),
}

fn start_or<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<StartOr<E>, Thrown> {
    match e.kind(v) {
        ValueKind::Undefined | ValueKind::Null => Ok(StartOr::None),
        _ if is_object(e, v) => options(e, h, v).map(StartOr::Options),
        _ => e.to_string(h, v).map(StartOr::Name).ok_or(Thrown),
    }
}

pub(crate) fn measure<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    _: SideRef,
    name: DomString,
    start_or_options: E::Value,
    end_mark: Option<DomString>,
) -> Result<SideRef, Thrown> {
    let (mut o, start_name) = match start_or(e, h, start_or_options)? {
        StartOr::None => (Options::default(), None),
        StartOr::Name(n) => (Options::default(), Some(n)),
        StartOr::Options(o) => (o, None),
    };
    let times = times(e, h, &o, start_name, end_mark);
    let (start, end) = times.map_err(|t| release_with(e, o.detail.take(), t))?;
    let detail = cloned_detail(e, h, o.detail)?;
    let r = entry(e, h, EntryState { name, kind: EntryKind::Measure, start, duration: end - start }, detail);
    Ok(buffered(e, h, r))
}

/// The start and end times of a measure.
fn times<E: Engine>(e: &mut E, h: &mut DomHost<E>, o: &Options<E>, start_name: Option<DomString>, end_mark: Option<DomString>) -> Result<(f64, f64), Thrown> {
    let given = o.detail.is_some() || o.duration.is_some() || o.end.is_some() || o.start.is_some();
    if given && end_mark.is_some() {
        return Err(throw(e, ErrorKind::Type, "an end mark beside measure options"));
    }
    if given && o.start.is_none() && o.end.is_none() {
        return Err(throw(e, ErrorKind::Type, "measure options with neither a start nor an end"));
    }
    if o.start.is_some() && o.duration.is_some() && o.end.is_some() {
        return Err(throw(e, ErrorKind::Type, "measure options with a start, a duration and an end"));
    }
    let end = match (&end_mark, &o.end, &o.start, o.duration) {
        (Some(m), _, _, _) => time_of(e, h, &Point::Name(m.clone()))?,
        (None, Some(p), _, _) => time_of(e, h, p)?,
        (None, None, Some(s), Some(d)) => time_of(e, h, s)? + d,
        _ => coarsen(h.now_ms()),
    };
    let start = match (&o.start, o.duration, &o.end, start_name) {
        (Some(s), _, _, _) => time_of(e, h, s)?,
        (None, Some(d), Some(_), _) => end - d,
        (None, _, _, Some(n)) => time_of(e, h, &Point::Name(n))?,
        _ => 0.0,
    };
    Ok((start, end))
}
