//! The window's Navigator (`cookie.rs` decides cookieEnabled). Its
//! NavigatorID is the HTML Standard's in the WebKit compatibility mode,
//! as the User-Agent string is WebKit's form; the platform is the one
//! every Mac reports.

use madcawl_js::{Engine, Root};
use madcawl_str::DomString;

use crate::convert::{Any, Thrown};
use crate::host::DomHost;
use crate::side::SideRef;

/// The language `language` and `languages` report.
const LANGUAGE: &str = "en-US";

/// `s`, ASCII as every string here is.
fn latin1(s: &str) -> DomString {
    DomString::from_latin1(s.as_bytes())
}

impl<E: Engine> DomHost<E> {
    /// Make `ua`, the User-Agent string the embedder's requests carry,
    /// what Navigator reports.
    pub fn set_user_agent(&mut self, ua: &str) {
        self.nav.user_agent = ua.into();
    }
}

pub(crate) fn app_code_name<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
    Ok(latin1("Mozilla"))
}

pub(crate) fn app_name<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
    Ok(latin1("Netscape"))
}

/// The User-Agent string after its `Mozilla/` prefix.
pub(crate) fn app_version<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
    let ua = &*h.nav.user_agent;
    Ok(latin1(ua.strip_prefix("Mozilla/").unwrap_or(ua)))
}

pub(crate) fn platform<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
    Ok(latin1("MacIntel"))
}

pub(crate) fn product<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
    Ok(latin1("Gecko"))
}

pub(crate) fn product_sub<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
    Ok(latin1("20030107"))
}

pub(crate) fn user_agent<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
    Ok(latin1(&h.nav.user_agent))
}

pub(crate) fn vendor<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
    Ok(latin1("Apple Computer, Inc."))
}

pub(crate) fn vendor_sub<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
    Ok(latin1(""))
}

pub(crate) fn language<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<DomString, Thrown> {
    Ok(latin1(LANGUAGE))
}

/// The same frozen array on every read, made on the first: the
/// languages never change.
pub(crate) fn languages<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<Any<E>, Thrown> {
    if let Some(l) = &h.nav.languages {
        return Ok(Any(e.retain(l.get())));
    }
    let s = e.string(latin1(LANGUAGE));
    let a = e.new_array(h.realm, &[s.get()]);
    e.release(s);
    if !e.freeze(h.realm, a.get()) {
        e.release(a);
        return Err(Thrown);
    }
    let out = e.retain(a.get());
    h.nav.languages = Some(Root::new(a));
    Ok(Any(out))
}

pub(crate) fn on_line<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<bool, Thrown> {
    Ok(true)
}

pub(crate) fn cookie_enabled<E: Engine>(_: &mut E, h: &mut DomHost<E>, _: SideRef) -> Result<bool, Thrown> {
    Ok(h.cookie_enabled())
}

pub(crate) fn java_enabled<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<bool, Thrown> {
    Ok(false)
}

/// No PDF viewer: a PDF is a download.
pub(crate) fn pdf_viewer_enabled<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<bool, Thrown> {
    Ok(false)
}

/// The logical processors the system reports; the standard lets a user
/// agent report fewer, so 1 when it reports none.
pub(crate) fn hardware_concurrency<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<u32, Thrown> {
    Ok(std::thread::available_parallelism().map_or(1, |n| u32::try_from(n.get()).unwrap_or(u32::MAX)))
}

/// No touch input.
pub(crate) fn max_touch_points<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<u32, Thrown> {
    Ok(0)
}

/// Every page is driven by an agent; sites that refuse automation are
/// told so, as madcawl does not hide it.
pub(crate) fn webdriver<E: Engine>(_: &mut E, _: &mut DomHost<E>, _: SideRef) -> Result<bool, Thrown> {
    Ok(true)
}
