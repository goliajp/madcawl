//! The Fetch Standard's Request: its constructor reads a URL or another
//! Request, then of the RequestInit dictionary `body`, `cache`,
//! `credentials`, `headers`, `method`, `mode`, `redirect` and `signal`
//! (the other members are left unread). A Request's signal is the one
//! its init or input gave, or a new one, not a signal following it.

use alt_url::Url;
use madcawl_js::{Engine, ErrorKind};
use madcawl_str::DomString;

use super::xml_http_request::byte_string;
use crate::convert::{Thrown, throw, usv_string};
use crate::dict::{dictionary, member};
use crate::fetch_body::{Body, FetchData, HEADERS, SIGNAL, SLOTS};
use crate::fetches::{Credentials, Redirect};
use crate::header_list::{Guard, HeaderList};
pub(crate) use crate::fetch_body::{array_buffer, blob, body, body_used, bytes, json, text};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};
use crate::xhr_http::{is_forbidden_method, is_token, normalize_method};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReqMode {
    Cors,
    NoCors,
    SameOrigin,
}

#[derive(Clone)]
pub(crate) struct RequestState {
    pub method: String,
    pub url: Url,
    pub mode: ReqMode,
    pub credentials: Credentials,
    pub cache: &'static str,
    pub redirect: Redirect,
    pub body: Body,
}

const MODES: [(&str, ReqMode); 3] = [("cors", ReqMode::Cors), ("no-cors", ReqMode::NoCors), ("same-origin", ReqMode::SameOrigin)];
const CREDENTIALS: [(&str, Credentials); 3] = [("omit", Credentials::Omit), ("same-origin", Credentials::SameOrigin), ("include", Credentials::Include)];
const CACHES: [&str; 6] = ["default", "no-store", "reload", "no-cache", "force-cache", "only-if-cached"];
const REDIRECTS: [(&str, Redirect); 3] = [("follow", Redirect::Follow), ("error", Redirect::Error), ("manual", Redirect::Manual)];

pub(crate) fn request<E: Engine>(h: &DomHost<E>, r: SideRef) -> &RequestState {
    match &h.sides.get(r).data {
        SideData::Fetch(f) => match &**f {
            FetchData::Request(x) => x,
            _ => unreachable!("a Request's side object"),
        },
        _ => unreachable!("a Request's side object"),
    }
}

/// The member `name` of `d`, a string that is one of `values`'s names.
fn enum_member<E: Engine, T: Copy>(e: &mut E, h: &mut DomHost<E>, d: Option<E::Value>, name: &str, values: &[(&'static str, T)]) -> Result<Option<(&'static str, T)>, Thrown> {
    let Some(d) = d else { return Ok(None) };
    let Some(v) = member(e, h, d, name)? else { return Ok(None) };
    let s = e.to_string(h, v.get());
    e.release(v);
    let s = s.ok_or(Thrown)?;
    match values.iter().find(|(n, _)| s == DomString::from_wtf8(n.as_bytes())) {
        Some(&found) => Ok(Some(found)),
        None if name == "mode" && s == DomString::from_wtf8(b"navigate") => Err(throw(e, ErrorKind::Type, "a request's mode may not be navigate")),
        None => Err(throw(e, ErrorKind::Type, "not a value of the enumeration")),
    }
}

/// The URL relative URLs resolve against in window or worker `w`.
fn base<E: Engine>(h: &DomHost<E>, w: u64) -> Url {
    match h.doc_of_window(w) {
        Some(doc) => h.base_url(doc).clone(),
        None => h.workers.live.get(&w).map_or_else(|| h.nav.url.clone(), |k| k.url.clone()),
    }
}

pub(crate) fn constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, input: E::Value, init: E::Value) -> Result<SideRef, Thrown> {
    let realm = h.caller_realm(e)?;
    let src = e.host_of(input, &crate::generated::RequestClass::<E>::DEF).and_then(|o| h.sides.of(o));
    let (mut state, mut list, mut signal) = from_input(e, h, realm, src, input)?;
    let d = dictionary(e, init, "the request's init")?;
    let body = match d {
        Some(d) => member(e, h, d, "body")?,
        None => None,
    };
    let read = read_init(e, h, d, &mut state, &mut list, &mut signal);
    let given = body.as_ref().is_some_and(|b| b.get() != E::null());
    let extracted = match read {
        Ok(()) if given && matches!(state.method.as_str(), "GET" | "HEAD") => Err(throw(e, ErrorKind::Type, "a GET or HEAD request has no body")),
        Ok(()) => match &body {
            Some(b) => super::xml_http_request_body::extract(e, h, b.get()).map(Some),
            None => Ok(None),
        },
        Err(t) => Err(t),
    };
    if let Some(b) = body {
        e.release(b);
    }
    take_body(e, h, src, &mut state, &mut list, extracted?)?;
    Ok(make(e, h, realm, state, list, signal))
}

/// What the input gives: another Request's state, headers and signal, or
/// a URL's defaults.
fn from_input<E: Engine>(e: &mut E, h: &mut DomHost<E>, realm: E::Realm, src: Option<SideRef>, input: E::Value) -> Result<(RequestState, HeaderList, Option<SideRef>), Thrown> {
    if let Some(s) = src {
        return Ok((request(h, s).clone(), h.headers_of(e, s).clone(), h.slot_side(e, s, SIGNAL)));
    }
    let w = h.window_of_realm(realm).expect("a live window's realm");
    let text = usv_string(e, h, input)?;
    let url = base(h, w).join(&text).map_err(|_| throw(e, ErrorKind::Type, "the URL does not parse"))?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(throw(e, ErrorKind::Type, "the URL has credentials"));
    }
    let state = RequestState {
        method: "GET".to_owned(), url, mode: ReqMode::Cors, credentials: Credentials::SameOrigin, cache: "default",
        redirect: Redirect::Follow, body: Body::default(),
    };
    Ok((state, HeaderList::new(Guard::Request), None))
}

/// The body the init gave (`extracted`), or else the input Request's,
/// which that Request no longer has.
fn take_body<E: Engine>(
    e: &mut E,
    h: &mut DomHost<E>,
    src: Option<SideRef>,
    state: &mut RequestState,
    list: &mut HeaderList,
    extracted: Option<(Option<Vec<u8>>, Option<String>)>,
) -> Result<(), Thrown> {
    if let Some((bytes, ty)) = extracted {
        if let Some(t) = ty.filter(|_| !list.has(b"content-type").unwrap_or(true)) {
            list.append(b"Content-Type", t.as_bytes()).map_err(|r| crate::fetch_body::refused(e, r))?;
        }
        state.body = Body { bytes: bytes.map(Into::into), used: false };
        return Ok(());
    }
    if state.body.bytes.is_none() {
        return Ok(());
    }
    if src.is_some_and(|s| h.body_unusable(e, s)) {
        return Err(throw(e, ErrorKind::Type, "the input request's body is used already"));
    }
    if matches!(state.method.as_str(), "GET" | "HEAD") {
        return Err(throw(e, ErrorKind::Type, "a GET or HEAD request has no body"));
    }
    if let Some(SideData::Fetch(f)) = src.map(|s| &mut h.sides.get_mut(s).data)
        && let FetchData::Request(x) = &mut **f
    {
        x.body.used = true;
    }
    Ok(())
}

/// Read the init members after `body` into `state`, `list` and `signal`.
fn read_init<E: Engine>(e: &mut E, h: &mut DomHost<E>, d: Option<E::Value>, state: &mut RequestState, list: &mut HeaderList, signal: &mut Option<SideRef>) -> Result<(), Thrown> {
    let caches: Vec<(&'static str, &'static str)> = CACHES.iter().map(|&c| (c, c)).collect();
    if let Some((c, _)) = enum_member(e, h, d, "cache", &caches)? {
        state.cache = c;
    }
    if let Some((_, c)) = enum_member(e, h, d, "credentials", &CREDENTIALS)? {
        state.credentials = c;
    }
    let headers = match d {
        Some(d) => member(e, h, d, "headers")?,
        None => None,
    };
    if let Some(v) = headers {
        let made = crate::fetch_body::header_list(e, h, v.get(), Guard::Request);
        e.release(v);
        *list = made?;
    }
    if let Some(v) = d.map(|d| member(e, h, d, "method")).transpose()?.flatten() {
        let s = e.to_string(h, v.get());
        e.release(v);
        let m = byte_string(e, &s.ok_or(Thrown)?)?;
        if !is_token(&m) || is_forbidden_method(&String::from_utf8_lossy(&m)) {
            return Err(throw(e, ErrorKind::Type, "not a method a request may have"));
        }
        state.method = normalize_method(&String::from_utf8_lossy(&m));
    }
    if let Some((_, m)) = enum_member(e, h, d, "mode", &MODES)? {
        state.mode = m;
    }
    if let Some((_, r)) = enum_member(e, h, d, "redirect", &REDIRECTS)? {
        state.redirect = r;
    }
    if let Some(v) = d.map(|d| member(e, h, d, "signal")).transpose()?.flatten() {
        let s = e.host_of(v.get(), &crate::generated::AbortSignalClass::<E>::DEF).and_then(|o| h.sides.of(o));
        let null = v.get() == E::null();
        e.release(v);
        match s {
            Some(s) => *signal = Some(s),
            None if null => *signal = None,
            None => return Err(throw(e, ErrorKind::Type, "the signal is not an AbortSignal")),
        }
    }
    checked_mode(e, state, list)
}

/// The checks on the cache mode and a no-cors request, whose headers get
/// the no-cors guard.
fn checked_mode<E: Engine>(e: &mut E, state: &RequestState, list: &mut HeaderList) -> Result<(), Thrown> {
    if state.cache == "only-if-cached" && state.mode != ReqMode::SameOrigin {
        return Err(throw(e, ErrorKind::Type, "only-if-cached needs the same-origin mode"));
    }
    if state.mode == ReqMode::NoCors {
        if !matches!(state.method.as_str(), "GET" | "HEAD" | "POST") {
            return Err(throw(e, ErrorKind::Type, "a no-cors request's method is GET, HEAD or POST"));
        }
        let mut nc = HeaderList::new(Guard::RequestNoCors);
        for (n, v) in std::mem::take(&mut list.list) {
            nc.append(n.as_bytes(), &v).map_err(|r| crate::fetch_body::refused(e, r))?;
        }
        *list = nc;
    }
    Ok(())
}

/// A new Request of `state`, its headers `list` and `signal` (a new one
/// for `None`).
fn make<E: Engine>(e: &mut E, h: &mut DomHost<E>, realm: E::Realm, state: RequestState, list: HeaderList, signal: Option<SideRef>) -> SideRef {
    let (r, w) = h.new_stream_object(e, realm, SideData::Fetch(Box::new(FetchData::Request(state))), SLOTS);
    h.attach_headers(e, r, list);
    let s = signal.unwrap_or_else(|| h.new_signal());
    let sw = h.wrap_side(e, s);
    h.put_slot(e, r, SIGNAL, sw.get());
    e.release(sw);
    e.release(w);
    r
}

pub(crate) fn method<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(DomString::from_wtf8(request(h, this).method.as_bytes()))
}

pub(crate) fn url<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<String, Thrown> {
    Ok(request(h, this).url.as_str().to_owned())
}

pub(crate) fn headers<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
    Ok(h.slot_side(e, this, HEADERS).expect("a Request's headers"))
}

pub(crate) fn signal<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
    Ok(h.slot_side(e, this, SIGNAL).expect("a Request's signal"))
}

fn name_of<T: Copy + PartialEq>(values: &[(&'static str, T)], v: T) -> DomString {
    DomString::from_wtf8(values.iter().find(|(_, x)| *x == v).expect("a listed value").0.as_bytes())
}

pub(crate) fn destination<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
    Ok(DomString::empty())
}

pub(crate) fn mode<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(name_of(&MODES, request(h, this).mode))
}

pub(crate) fn credentials<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(name_of(&CREDENTIALS, request(h, this).credentials))
}

pub(crate) fn cache<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(DomString::from_wtf8(request(h, this).cache.as_bytes()))
}

pub(crate) fn redirect<E: Engine>(_: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<DomString, Thrown> {
    Ok(name_of(&REDIRECTS, request(h, this).redirect))
}

pub(crate) fn clone<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<SideRef, Thrown> {
    if h.body_unusable(e, this) {
        return Err(throw(e, ErrorKind::Type, "the body is used already"));
    }
    let realm = h.caller_realm(e)?;
    let (state, list, signal) = (request(h, this).clone(), h.headers_of(e, this).clone(), h.slot_side(e, this, SIGNAL));
    Ok(make(e, h, realm, state, list, signal))
}
