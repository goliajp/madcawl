//! The Fetch Standard's Body mixin of a Request and a Response: the body
//! is held whole, as its bytes. Its `body` stream is made when first
//! read, one chunk of all the bytes and then closed. Reading the body
//! (`text`, `json`, `arrayBuffer`, `bytes`, `blob`) uses it up, and is
//! refused once it is used or its stream is locked or read from; what
//! it reads to resolves in a task. A Request's or Response's headers,
//! body stream and signal are members of its wrapper, made with it.

use std::rc::Rc;

use madcawl_js::{Engine, ErrorKind, Owned};
use madcawl_str::DomString;

use crate::convert::{Any, Thrown, throw};
use crate::header_list::{Guard, HeaderList};
use crate::host::DomHost;
use crate::side::{SideData, SideRef};

/// The members of a Request's or Response's wrapper.
pub(crate) const HEADERS: usize = 0;
pub(crate) const STREAM: usize = 1;
pub(crate) const SIGNAL: usize = 2;
pub(crate) const SLOTS: usize = 3;

/// A Headers object's, a Request's or a Response's side object.
pub(crate) enum FetchData {
    Headers(HeaderList),
    Request(crate::impls::request::RequestState),
    Response(crate::impls::response::ResponseState),
}

impl FetchData {
    pub(crate) fn class<E: Engine>(&self) -> &'static madcawl_js::ClassDef<E, DomHost<E>> {
        match self {
            FetchData::Headers(_) => &crate::generated::HeadersClass::<E>::DEF,
            FetchData::Request(_) => &crate::generated::RequestClass::<E>::DEF,
            FetchData::Response(_) => &crate::generated::ResponseClass::<E>::DEF,
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct Body {
    /// `None` for no body (null).
    pub bytes: Option<Rc<[u8]>>,
    pub used: bool,
}

/// What a body is read as.
#[derive(Clone, Copy)]
pub(crate) enum Read {
    ArrayBuffer,
    Blob,
    Bytes,
    Json,
    Text,
}

impl<E: Engine> DomHost<E> {
    pub(crate) fn body(&self, r: SideRef) -> &Body {
        match &self.sides.get(r).data {
            SideData::Fetch(f) => match &**f {
                FetchData::Request(x) => &x.body,
                FetchData::Response(x) => &x.body,
                FetchData::Headers(_) => unreachable!("a Request's or a Response's side object"),
            },
            _ => unreachable!("a Request's or a Response's side object"),
        }
    }

    fn body_mut(&mut self, r: SideRef) -> &mut Body {
        match &mut self.sides.get_mut(r).data {
            SideData::Fetch(f) => match &mut **f {
                FetchData::Request(x) => &mut x.body,
                FetchData::Response(x) => &mut x.body,
                FetchData::Headers(_) => unreachable!("a Request's or a Response's side object"),
            },
            _ => unreachable!("a Request's or a Response's side object"),
        }
    }

    /// The side object of the wrapper in slot `i` of `r`, if any.
    pub(crate) fn slot_side(&self, e: &E, r: SideRef, i: usize) -> Option<SideRef> {
        let v = self.slot(r, i);
        let any = &crate::generated::EventTargetClass::<E>::DEF;
        let class = match i {
            HEADERS => &crate::generated::HeadersClass::<E>::DEF,
            STREAM => &crate::generated::ReadableStreamClass::<E>::DEF,
            _ => any,
        };
        (v != E::undefined()).then(|| e.host_of(v, class)).flatten().and_then(|o| self.sides.of(o))
    }

    /// A new Headers object of `list`, put in slot `HEADERS` of `r`.
    pub(crate) fn attach_headers(&mut self, e: &mut E, r: SideRef, list: HeaderList) {
        let hr = self.sides.add(SideData::Fetch(Box::new(FetchData::Headers(list))));
        let w = self.wrap_side(e, hr);
        self.put_slot(e, r, HEADERS, w.get());
        e.release(w);
    }

    pub(crate) fn header_list(&self, r: SideRef) -> &HeaderList {
        match &self.sides.get(r).data {
            SideData::Fetch(f) => match &**f {
                FetchData::Headers(l) => l,
                _ => unreachable!("a Headers object's side object"),
            },
            _ => unreachable!("a Headers object's side object"),
        }
    }

    pub(crate) fn header_list_mut(&mut self, r: SideRef) -> &mut HeaderList {
        match &mut self.sides.get_mut(r).data {
            SideData::Fetch(f) => match &mut **f {
                FetchData::Headers(l) => l,
                _ => unreachable!("a Headers object's side object"),
            },
            _ => unreachable!("a Headers object's side object"),
        }
    }

    /// The header list of Request or Response `r`.
    pub(crate) fn headers_of(&self, e: &E, r: SideRef) -> &HeaderList {
        let hr = self.slot_side(e, r, HEADERS).expect("a Request's or a Response's headers");
        self.header_list(hr)
    }

    /// Whether `r`'s body stream is locked or has been read from.
    fn stream_busy(&self, e: &E, r: SideRef) -> bool {
        self.slot_side(e, r, STREAM).is_some_and(|s| self.rs(s).disturbed || self.rs(s).reader.is_some())
    }

    pub(crate) fn body_used(&self, e: &E, r: SideRef) -> bool {
        self.body(r).used || self.slot_side(e, r, STREAM).is_some_and(|s| self.rs(s).disturbed)
    }

    /// Whether `r`'s body can no longer be read or cloned.
    pub(crate) fn body_unusable(&self, e: &E, r: SideRef) -> bool {
        self.body(r).bytes.is_some() && (self.body(r).used || self.stream_busy(e, r))
    }

    /// The `body` stream of `r`, made on first read; null for no body.
    pub(crate) fn body_stream(&mut self, e: &mut E, r: SideRef) -> Result<Owned<E::Value>, Thrown> {
        if self.slot(r, STREAM) != E::undefined() {
            return Ok(e.retain(self.slot(r, STREAM)));
        }
        let Some(bytes) = self.body(r).bytes.clone() else { return Ok(crate::convert::plain::<E>(E::null())) };
        let realm = self.caller_realm(e)?;
        let s = self.readable_new(e, realm, E::undefined(), E::undefined())?;
        let w = self.wrap_side(e, s);
        if !bytes.is_empty() {
            let chunk = crate::dict::got::<E>(e.new_bytes(realm, bytes.to_vec(), false))?;
            self.controller_enqueue(e, s, chunk.get())?;
            e.release(chunk);
        }
        self.controller_close(e, s)?;
        self.rs_mut(s).disturbed = self.body(r).used;
        self.put_slot(e, r, STREAM, w.get());
        Ok(w)
    }

    /// Read `r`'s body as `how`: a promise of the caller's realm.
    pub(crate) fn consume_body(&mut self, e: &mut E, r: SideRef, how: Read) -> Result<Any<E>, Thrown> {
        let realm = self.caller_realm(e)?;
        if self.body_unusable(e, r) {
            let x = self.error_value(e, ErrorKind::Type, "the body is used already");
            return rejected(e, self, realm, x);
        }
        if let Some(s) = self.slot_side(e, r, STREAM) {
            self.reset_queue(e, s);
            self.rs_mut(s).disturbed = true;
            if self.rs(s).state == crate::readable::State::Readable {
                self.readable_close(e, s);
            }
        }
        let body = self.body_mut(r);
        body.used = body.bytes.is_some();
        let bytes = body.bytes.clone().unwrap_or_else(|| Rc::from(&[][..]));
        let v = match how {
            Read::ArrayBuffer => e.new_bytes(realm, bytes.to_vec(), true),
            Read::Bytes => e.new_bytes(realm, bytes.to_vec(), false),
            Read::Text => e.string(DomString::from_wtf8(crate::impls::blob::utf8_decode(&bytes).as_bytes())),
            Read::Json => {
                let text = DomString::from_wtf8(crate::impls::blob::utf8_decode(&bytes).as_bytes());
                match e.parse_json(realm, &text) {
                    Some(v) => v,
                    None => {
                        let x = self.error_value(e, ErrorKind::Syntax, "the body is not JSON");
                        return rejected(e, self, realm, x);
                    }
                }
            }
            Read::Blob => {
                let ty = crate::xhr_http::header(&self.headers_of(e, r).list, "content-type");
                let ty = ty.map(|t| String::from_utf8_lossy(&t).to_ascii_lowercase()).unwrap_or_default();
                let b = crate::impls::blob::new_blob(self, bytes, ty);
                self.wrap_side(e, b)
            }
        };
        crate::impls::blob::settle_later(e, self, realm, v)
    }
}

/// A promise of `realm` rejected with `reason`, which it takes.
pub(crate) fn rejected<E: Engine>(e: &mut E, h: &mut DomHost<E>, realm: E::Realm, reason: Owned<E::Value>) -> Result<Any<E>, Thrown> {
    let Some(d) = e.new_promise(realm) else {
        e.release(reason);
        return Err(Thrown);
    };
    // a promise's own reject function runs no page script
    let r = e.call(h, d.reject.get(), E::undefined(), &[reason.get()]);
    for v in [r, reason, d.reject, d.resolve] {
        e.release(v);
    }
    Ok(Any(d.promise))
}

/// The header list a HeadersInit `init` makes, with `guard`.
pub(crate) fn header_list<E: Engine>(e: &mut E, h: &mut DomHost<E>, init: E::Value, guard: Guard) -> Result<HeaderList, Thrown> {
    let mut list = HeaderList::new(guard);
    crate::impls::headers::fill(e, h, &mut list, init)?;
    Ok(list)
}

/// A TypeError for what a header list refused.
pub(crate) fn refused<E: Engine>(e: &mut E, r: crate::header_list::Refused) -> Thrown {
    throw(e, ErrorKind::Type, r.0)
}

pub(crate) fn body<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
    h.body_stream(e, this).map(Any)
}

pub(crate) fn body_used<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<bool, Thrown> {
    Ok(h.body_used(e, this))
}

macro_rules! reads {
    ($($name:ident => $how:ident),*) => {$(
        pub(crate) fn $name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: SideRef) -> Result<Any<E>, Thrown> {
            h.consume_body(e, this, Read::$how)
        }
    )*};
}

reads!(array_buffer => ArrayBuffer, blob => Blob, bytes => Bytes, json => Json, text => Text);
