//! The Fetch Standard's Response: made by script (`default`), by
//! `Response.error()` and `Response.redirect()`, or by a fetch from what
//! came back (`basic` for the window's origin, `cors` for another).
//! The ResponseInit dictionary's `headers`, `status` and `statusText`
//! are read; `Response.json()` is not bound yet.

use std::rc::Rc;

use madcawl_js::{Engine, ErrorKind};
use madcawl_str::DomString;

use super::xml_http_request::byte_string;
use crate::convert::{Thrown, throw};
use crate::dict::{convert, dictionary, member};
use crate::fetch_body::{Body, FetchData, HEADERS, SLOTS};
use crate::header_list::{Guard, HeaderList};
pub(crate) use crate::fetch_body::{array_buffer, blob, body, body_used, bytes, json, text};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RespType {
    Basic,
    Cors,
    Default,
    Error,
}

#[derive(Clone)]
pub(crate) struct ResponseState {
    pub ty: RespType,
    pub url: Option<String>,
    pub redirected: bool,
    pub status: u16,
    pub status_text: Vec<u8>,
    pub body: Body,
}

fn response<E: Engine>(h: &DomHost<E>, r: SideRef) -> &ResponseState {
    match &h.sides.get(r).data {
        SideData::Fetch(f) => match &**f {
            FetchData::Response(x) => x,
            _ => unreachable!("a Response's side object"),
        },
        _ => unreachable!("a Response's side object"),
    }
}

/// A status whose response has a null body.
fn null_body_status(s: u16) -> bool {
    matches!(s, 101 | 103 | 204 | 205 | 304)
}

/// A new Response of `state` and its headers `list`, in `realm`.
pub(crate) fn make<E: Engine>(e: &mut E, h: &mut DomHost<E>, realm: E::Realm, state: ResponseState, list: HeaderList) -> SideRef {
    let (r, w) = h.new_stream_object(e, realm, SideData::Fetch(Box::new(FetchData::Response(state))), SLOTS);
    h.attach_headers(e, r, list);
    e.release(w);
    r
}

/// A response a fetch got: `body` `None` for one of a null body status
/// or for a HEAD request.
pub(crate) fn fetched(status: u16, status_text: Vec<u8>, url: String, redirected: bool, cors: bool, body: Option<Vec<u8>>) -> ResponseState {
    let body = body.filter(|_| !null_body_status(status));
    let ty = if cors { RespType::Cors } else { RespType::Basic };
    ResponseState { ty, url: Some(url), redirected, status, status_text, body: Body { bytes: body.map(Rc::from), used: false } }
}

/// A reason phrase: no CR or LF, no control characters but tab.
fn reason_phrase(b: &[u8]) -> bool {
    b.iter().all(|&c| c == b'\t' || (c >= 0x20 && c != 0x7F))
}

pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, body: E::Value, init: E::Value) -> Result<SideRef, Thrown> {
    let realm = h.caller_realm(e)?;
    let d = dictionary(e, init, "the response's init")?;
    let headers = match d {
        Some(d) => member(e, h, d, "headers")?,
        None => None,
    };
    let list = match headers {
        Some(v) => {
            let made = crate::fetch_body::header_list(e, h, v.get(), Guard::Response);
            e.release(v);
            made?
        }
        None => HeaderList::new(Guard::Response),
    };
    let status = match d {
        Some(d) => convert(e, h, d, "status", |e, h, v| crate::args::to_long(e, h, v))?,
        None => None,
    };
    let status = status.unwrap_or(200);
    if !(200..=599).contains(&status) {
        return Err(throw(e, ErrorKind::Range, "a response's status is from 200 to 599"));
    }
    let text = match d {
        Some(d) => convert(e, h, d, "statusText", |e, h, v| {
            let s = e.to_string(h, v).ok_or(Thrown)?;
            byte_string(e, &s)
        })?,
        None => None,
    };
    let text = text.unwrap_or_default();
    if !reason_phrase(&text) {
        return Err(throw(e, ErrorKind::Type, "not a reason phrase"));
    }
    let status = status as u16;
    let (bytes, ty) = super::xml_http_request_body::extract(e, h, body)?;
    if bytes.is_some() && null_body_status(status) {
        return Err(throw(e, ErrorKind::Type, "a response of this status has no body"));
    }
    let mut list = list;
    if let Some(t) = ty.filter(|_| !list.has(b"content-type").unwrap_or(true)) {
        let saved = std::mem::replace(&mut list.guard, Guard::None);
        list.append(b"Content-Type", t.as_bytes()).map_err(|r| crate::fetch_body::refused(e, r))?;
        list.guard = saved;
    }
    let state = ResponseState { ty: RespType::Default, url: None, redirected: false, status, status_text: text, body: Body { bytes: bytes.map(Rc::from), used: false } };
    Ok(make(e, h, realm, state, list))
}

pub(crate) fn error<E: Engine>(e: &mut E, h: &mut DomHost<E>) -> Result<SideRef, Thrown> {
    let realm = h.caller_realm(e)?;
    let state = ResponseState { ty: RespType::Error, url: None, redirected: false, status: 0, status_text: Vec::new(), body: Body::default() };
    Ok(make(e, h, realm, state, HeaderList::new(Guard::Immutable)))
}

pub(crate) fn redirect<E: Engine>(e: &mut E, h: &mut DomHost<E>, url: String, status: E::Value) -> Result<SideRef, Thrown> {
    let realm = h.caller_realm(e)?;
    let w = h.window_of_realm(realm).expect("a live window's realm");
    let base = match h.doc_of_window(w) {
        Some(doc) => h.base_url(doc).clone(),
        None => h.nav.url.clone(),
    };
    let parsed = base.join(&url).map_err(|_| throw(e, ErrorKind::Type, "the URL does not parse"))?;
    let status = if status == E::undefined() { 302 } else { crate::args::to_long(e, h, status)? };
    if ![301, 302, 303, 307, 308].contains(&status) {
        return Err(throw(e, ErrorKind::Range, "not a redirect status"));
    }
    let mut list = HeaderList::new(Guard::None);
    list.append(b"Location", parsed.as_str().as_bytes()).map_err(|r| crate::fetch_body::refused(e, r))?;
    list.guard = Guard::Immutable;
    let state = ResponseState { ty: RespType::Default, url: None, redirected: false, status: status as u16, status_text: Vec::new(), body: Body::default() };
    Ok(make(e, h, realm, state, list))
}

pub(crate) fn r#type<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    let s = match response(h, this).ty {
        RespType::Basic => "basic",
        RespType::Cors => "cors",
        RespType::Default => "default",
        RespType::Error => "error",
    };
    Ok(DomString::from_wtf8(s.as_bytes()))
}

pub(crate) fn url<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<String, Thrown> {
    // the URL without its fragment, as the standard serializes it here
    let u = response(h, this).url.clone().unwrap_or_default();
    Ok(u.split_once('#').map_or(u.clone(), |(a, _)| a.to_owned()))
}

pub(crate) fn redirected<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
    Ok(response(h, this).redirected)
}

pub(crate) fn status<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<u16, Thrown> {
    Ok(response(h, this).status)
}

pub(crate) fn ok<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
    Ok((200..=299).contains(&response(h, this).status))
}

pub(crate) fn status_text<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(DomString::from_latin1(&response(h, this).status_text))
}

pub(crate) fn headers<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
    Ok(h.slot_side(e, this, HEADERS).expect("a Response's headers"))
}

pub(crate) fn clone<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
    if h.body_unusable(e, this) {
        return Err(throw(e, ErrorKind::Type, "the body is used already"));
    }
    let realm = h.caller_realm(e)?;
    let (state, list) = (response(h, this).clone(), h.headers_of(e, this).clone());
    Ok(make(e, h, realm, state, list))
}
