//! `fetch()`: a Request made of its arguments goes to the embedder as
//! an XMLHttpRequest's does (`fetches.rs`), and its promise resolves
//! with a Response once the whole response came, or rejects with a
//! TypeError for a network error and with the signal's reason when the
//! request's signal aborts. A redirect is followed by the network
//! service: `redirect: "manual"` is refused, and with `"error"` the
//! network service fails the request at the first redirect, before the
//! next hop goes out. A no-cors request goes only to the window's own
//! origin, as a same-origin one; to another it is refused, as an opaque
//! response is not made yet. A window or worker that is gone, or a
//! worker that closed, makes none: its fetch rejects.

use madcawl_js::{Engine, ErrorKind, Owned, Root};

use crate::convert::{Thrown, arg, run};
use crate::fetch_body::SIGNAL;
use crate::fetches::{Credentials, FetchRequest, FetchResponse, Mode, Owner, Redirect};
use crate::frames::same_origin;
use crate::host::DomHost;
use crate::impls::request::{ReqMode, request};
use crate::side::SideRef;

/// What a fetch waiting on its response keeps.
pub(crate) struct FetchCall<E: Engine> {
    pub resolve: Root<E>,
    pub reject: Root<E>,
    /// The request's signal, and its wrapper, which keeps it.
    pub signal: SideRef,
    pub signal_wrapper: Root<E>,
    pub window: u64,
    pub url: String,
    pub credentials: bool,
    pub head: bool,
}

impl<E: Engine> FetchCall<E> {
    pub(crate) fn release(self, e: &mut E) {
        for r in [self.resolve, self.reject, self.signal_wrapper] {
            r.release(e);
        }
    }
}

fn fetch<E: Engine>(e: &mut E, h: &mut DomHost<E>, w: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    run(e, h, |e, h| {
        let realm = h.caller_realm(e)?;
        let d = e.new_promise(realm).ok_or(Thrown)?;
        let made = crate::impls::request::constructor(e, h, arg::<E>(args, 0), arg::<E>(args, 1));
        // what the constructor or the checks threw rejects the promise
        let out = match made.and_then(|r| start(e, h, w, r, &d)).map_err(|_| e.take_exception()) {
            Ok(()) => Ok(()),
            Err(Some(x)) => {
                settle(e, h, d.reject.get(), x.get());
                e.release(x);
                Ok(())
            }
            Err(None) => Err(Thrown),
        };
        e.release(d.resolve);
        e.release(d.reject);
        match out {
            Ok(()) => Ok(crate::convert::Any(d.promise)),
            Err(t) => {
                e.release(d.promise);
                Err(t)
            }
        }
    })
}

/// Call `f`, a promise's own resolve or reject function, with `v`.
fn settle<E: Engine>(e: &mut E, h: &mut DomHost<E>, f: E::Value, v: E::Value) {
    let r = e.call(h, f, E::undefined(), &[v]);
    e.release(r);
}

/// Ask for request `r`'s fetch, which settles `d`'s promise.
fn start<E: Engine>(e: &mut E, h: &mut DomHost<E>, w: u64, r: SideRef, d: &madcawl_js::Deferred<E::Value>) -> Result<(), Thrown> {
    if !h.window_alive(w) {
        return Err(crate::convert::throw(e, ErrorKind::Type, "its window is gone"));
    }
    let signal = h.slot_side(e, r, SIGNAL).expect("a Request's signal");
    if h.signal(signal).aborted {
        let reason = h.reason(e, signal);
        settle(e, h, d.reject.get(), reason.get());
        e.release(reason);
        return Ok(());
    }
    let x = request(h, r).clone();
    let cross = !same_origin(&x.url.origin(), &h.origin_of(w));
    let mode = match x.mode {
        ReqMode::Cors => Mode::Cors,
        ReqMode::SameOrigin => Mode::SameOrigin,
        ReqMode::NoCors if !cross => Mode::SameOrigin,
        ReqMode::NoCors => return Err(crate::convert::throw(e, ErrorKind::Type, "a no-cors request to another origin is not supported yet")),
    };
    if x.redirect == Redirect::Manual {
        return Err(crate::convert::throw(e, ErrorKind::Type, "manual redirects are not supported yet"));
    }
    let headers = h.headers_of(e, r).list.clone();
    let body = x.body.bytes.as_ref().map(|b| b.to_vec());
    let initiator = h.initiator_of(w);
    let (method, url, credentials, redirect) = (x.method.clone(), x.url.as_str().to_owned(), x.credentials, x.redirect);
    let req = FetchRequest { id: 0, destination: "fetch", method, url, headers, body, initiator, credentials, mode, redirect };
    let local = h.local_response(&req, &x.url, cross);
    let sw = h.wrap_side(e, signal);
    let call = FetchCall {
        resolve: Root::new(e.retain(d.resolve.get())),
        reject: Root::new(e.retain(d.reject.get())),
        signal,
        signal_wrapper: Root::new(sw),
        window: w,
        url: x.url.as_str().to_owned(),
        credentials: x.credentials == Credentials::Include,
        head: x.method == "HEAD",
    };
    h.start_fetch(req, Owner::Fetch(Box::new(call)), local);
    Ok(())
}

impl<E: Engine> DomHost<E> {
    /// The fetch of `call` ended with `response`, or a network error.
    pub(crate) fn fetch_settled(&mut self, e: &mut E, call: FetchCall<E>, response: Option<FetchResponse>) {
        let Some(realm) = self.realm_of(call.window) else { return call.release(e) };
        let Some(resp) = response else {
            let x = self.error_value(e, ErrorKind::Type, "Failed to fetch");
            settle(e, self, call.reject.get(), x.get());
            e.release(x);
            return call.release(e);
        };
        let cors = self.filtered(call.window, resp.cors, &resp.url);
        let headers = crate::xhr_http::visible(resp.headers, cors, call.credentials);
        let list = crate::header_list::HeaderList { list: headers, guard: crate::header_list::Guard::Immutable };
        let redirected = resp.url != call.url;
        let body = (!call.head).then_some(resp.body);
        let state = crate::impls::response::fetched(resp.status, resp.status_text.into_bytes(), resp.url, redirected, cors, body);
        let r = crate::impls::response::make(e, self, realm, state, list);
        let w = self.wrap_side(e, r);
        settle(e, self, call.resolve.get(), w.get());
        e.release(w);
        call.release(e);
    }

    /// Signal `s` aborted: the fetches it was given reject with its
    /// reason and are not waited on any more.
    pub(crate) fn abort_fetches(&mut self, e: &mut E, s: SideRef) {
        let ids: Vec<u64> = self.fetches.waiting.iter().filter(|(_, o)| matches!(o, Owner::Fetch(c) if c.signal == s)).map(|(&id, _)| id).collect();
        for id in ids {
            let Some(Owner::Fetch(call)) = self.fetches.waiting.remove(&id) else { unreachable!("a listed fetch") };
            self.cancel_fetch(e, id);
            let reason = self.reason(e, s);
            settle(e, self, call.reject.get(), reason.get());
            e.release(reason);
            call.release(e);
        }
    }
}

// SAFETY: called as a host function made for E and DomHost<E>
pub(crate) unsafe extern "C" fn fetch_abi<E: Engine>(ctx: *mut madcawl_js::Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { crate::shell::op_data(ctx, this, argv, argc, fetch::<E>) }
}
