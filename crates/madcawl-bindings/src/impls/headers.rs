//! The Fetch Standard's Headers over a header list (`header_list.rs`).
//! Names and values are ByteStrings, given as DOMStrings and checked
//! here. Its iterators are over the sorted and combined list as it was
//! when each was made.

use madcawl_js::{Engine, ErrorKind, Key};
use madcawl_str::DomString;

use super::xml_http_request::byte_string;
use crate::convert::{Any, Thrown, array_in, throw};
use crate::dict::{Flow, for_each_item, got, is_object, iterator_method};
use crate::fetch_body::{FetchData, refused};
use crate::header_list::{Guard, HeaderList, MAX_HEADERS};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

fn bytes_of<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<Vec<u8>, Thrown> {
    let s = e.to_string(h, v).ok_or(Thrown)?;
    byte_string(e, &s)
}

/// A header given as a sequence of exactly a name and a value.
fn pair<E: Engine>(e: &mut E, h: &mut DomHost<E>, v: E::Value) -> Result<(Vec<u8>, Vec<u8>), Thrown> {
    let method = if is_object(e, v) { iterator_method(e, h, v)? } else { None };
    let Some(method) = method else { return Err(throw(e, ErrorKind::Type, "a header is not a sequence")) };
    let mut items = Vec::new();
    let r = for_each_item(e, h, v, method.get(), |e, h, item| {
        items.push(bytes_of(e, h, item)?);
        Ok(if items.len() > 2 { Flow::Stop } else { Flow::Next })
    });
    e.release(method);
    r?;
    match <[Vec<u8>; 2]>::try_from(items) {
        Ok([k, v]) => Ok((k, v)),
        Err(_) => Err(throw(e, ErrorKind::Type, "a header is not a name and a value")),
    }
}

/// Append to `list` the headers of HeadersInit `init`: a sequence of
/// pairs (another Headers object among them) or a record.
pub(crate) fn fill<E: Engine>(e: &mut E, h: &mut DomHost<E>, list: &mut HeaderList, init: E::Value) -> Result<(), Thrown> {
    if init == E::undefined() {
        return Ok(());
    }
    if !is_object(e, init) {
        return Err(throw(e, ErrorKind::Type, "the headers are neither a sequence nor a record"));
    }
    let mut pairs = Vec::new();
    match iterator_method(e, h, init)? {
        Some(method) => {
            let r = for_each_item(e, h, init, method.get(), |e, h, item| {
                pairs.push(pair(e, h, item)?);
                Ok(if pairs.len() > MAX_HEADERS { Flow::Stop } else { Flow::Next })
            });
            e.release(method);
            r?;
        }
        None => {
            let realm = h.realm;
            let arr = got::<E>(e.own_entries(h, realm, init))?;
            let mut strings = Vec::new();
            for i in 0.. {
                let item = e.get(h, arr.get(), Key::Index(i));
                let s = e.as_string(item.get());
                e.release(item);
                let Some(s) = s else { break };
                match byte_string(e, &s) {
                    Ok(b) => strings.push(b),
                    Err(t) => {
                        e.release(arr);
                        return Err(t);
                    }
                }
            }
            e.release(arr);
            let mut it = strings.into_iter();
            while let (Some(k), Some(v)) = (it.next(), it.next()) {
                pairs.push((k, v));
            }
        }
    }
    for (k, v) in pairs {
        list.append(&k, &v).map_err(|r| refused(e, r))?;
    }
    Ok(())
}

pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, init: E::Value) -> Result<SideRef, Thrown> {
    let mut list = HeaderList::new(Guard::None);
    fill(e, h, &mut list, init)?;
    Ok(h.sides.add(SideData::Fetch(Box::new(FetchData::Headers(list)))))
}

/// A change of a header list, given a name and a value.
type Change = fn(&mut HeaderList, &[u8], &[u8]) -> Result<(), crate::header_list::Refused>;

/// What an iterator gives for a name and a value, made in a realm.
type Item<E> = fn(&mut E, <E as Engine>::Realm, String, Vec<u8>) -> madcawl_js::Owned<<E as Engine>::Value>;

fn change<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    this: SideRef,
    name: &DomString,
    value: Option<&DomString>,
    f: Change,
) -> Result<(), Thrown> {
    let n = byte_string(e, name)?;
    let v = match value {
        Some(v) => byte_string(e, v)?,
        None => Vec::new(),
    };
    f(h.header_list_mut(this), &n, &v).map_err(|r| refused(e, r))
}

pub(crate) fn append<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, name: DomString, value: DomString) -> Result<(), Thrown> {
    change(e, h, this, &name, Some(&value), HeaderList::append)
}

pub(crate) fn set<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, name: DomString, value: DomString) -> Result<(), Thrown> {
    change(e, h, this, &name, Some(&value), HeaderList::set)
}

pub(crate) fn delete<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, name: DomString) -> Result<(), Thrown> {
    change(e, h, this, &name, None, |l, n, _| l.delete(n))
}

pub(crate) fn get<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, name: DomString) -> Result<Option<DomString>, Thrown> {
    let n = byte_string(e, &name)?;
    let v = h.header_list(this).get(&n).map_err(|r| refused(e, r))?;
    Ok(v.map(|v| DomString::from_latin1(&v)))
}

pub(crate) fn has<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, name: DomString) -> Result<bool, Thrown> {
    let n = byte_string(e, &name)?;
    h.header_list(this).has(&n).map_err(|r| refused(e, r))
}

pub(crate) fn get_set_cookie<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    let realm = h.caller_realm(e)?;
    let items = h.header_list(this).set_cookies().into_iter().map(|v| e.string(DomString::from_latin1(&v))).collect();
    Ok(Any(array_in(e, realm, items)))
}

/// An Array Iterator over the sorted list, each pair made by `item`.
fn iterate<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, item: Item<E>) -> Result<Any<E>, Thrown> {
    let realm = h.caller_realm(e)?;
    let items = h.header_list(this).sorted().into_iter().map(|(k, v)| item(e, realm, k, v)).collect();
    let arr = array_in(e, realm, items);
    let it = e.array_values(h, realm, arr.get());
    e.release(arr);
    Ok(Any(got::<E>(it)?))
}

pub(crate) fn entries<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    iterate(e, h, this, |e, realm, k, v| {
        let pair = vec![e.string(DomString::from_latin1(k.as_bytes())), e.string(DomString::from_latin1(&v))];
        array_in(e, realm, pair)
    })
}

pub(crate) fn keys<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    iterate(e, h, this, |e, _, k, _| e.string(DomString::from_latin1(k.as_bytes())))
}

pub(crate) fn values<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    iterate(e, h, this, |e, _, _, v| e.string(DomString::from_latin1(&v)))
}

/// Calls `callback(value, name, headers)` for each pair of the sorted
/// list as it is at that index, the list read again after each call.
pub(crate) fn for_each<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef, callback: E::Value, this_arg: E::Value) -> Result<(), Thrown> {
    if !e.is_callable(callback) {
        return Err(throw(e, ErrorKind::Type, "forEach takes a function"));
    }
    let me = h.wrap_side(e, this);
    let mut i = 0;
    let r = loop {
        let Some((k, v)) = h.header_list(this).sorted().into_iter().nth(i) else { break Ok(()) };
        let (k, v) = (e.string(DomString::from_latin1(k.as_bytes())), e.string(DomString::from_latin1(&v)));
        let out = e.call(h, callback, this_arg, &[v.get(), k.get(), me.get()]);
        e.release(k);
        e.release(v);
        if let Err(t) = got::<E>(out).map(|o| e.release(o)) {
            break Err(t);
        }
        i += 1;
    };
    e.release(me);
    r
}
