//! A FETCH's credentials mode and mode, read the same way on every
//! connection: the strictest of the values it carries, so a requester
//! gets more only by asking for it, and a compromised one gains nothing
//! by repeating a field or leaving it out. Without a credentials value
//! none go; without a mode the request is cors, whose response another
//! origin must allow. Credentials rank omit, then same-origin, then
//! include; modes rank same-origin, then cors, then no-cors. A navigation is
//! fetched in no-cors mode whatever it carries: it is the user's, and
//! only the host may make one.

use madcawl_net::fetch::{Credentials, Destination, Mode};
use madcawl_net::wire::{Frame, NESTED_NAVIGATION, tag};

/// The strictest of the frame's values for `t`, each mapped to its rank
/// by `rank`; `none` when it has none.
fn strictest(frame: &Frame, t: u8, rank: fn(&[u8]) -> Option<u8>, none: u8, what: &'static str) -> Result<u8, &'static str> {
    frame.all(t).try_fold(None, |low: Option<u8>, v| rank(v).map(|r| Some(low.map_or(r, |l| l.min(r)))).ok_or(what)).map(|r| r.unwrap_or(none))
}

/// The frame's credentials mode: values 0 (omit), 2 (same-origin) and 1
/// (include).
pub(crate) fn credentials_of(frame: &Frame) -> Result<Credentials, &'static str> {
    let rank = |v: &[u8]| match v {
        [0] => Some(0),
        [2] => Some(1),
        [1] => Some(2),
        _ => None,
    };
    let r = strictest(frame, tag::CREDENTIALS, rank, 0, "a credentials value other than 0, 1 and 2")?;
    Ok([Credentials::Omit, Credentials::SameOrigin, Credentials::Include][usize::from(r)])
}

/// The frame's mode: values 2 (same-origin), 1 (cors) and 0 (no-cors);
/// no-cors for a navigation.
pub(crate) fn mode_of(frame: &Frame, navigation: bool) -> Result<Mode, &'static str> {
    let rank = |v: &[u8]| match v {
        [2] => Some(0),
        [1] => Some(1),
        [0] => Some(2),
        _ => None,
    };
    let r = strictest(frame, tag::MODE, rank, 1, "a mode value other than 0, 1 and 2")?;
    Ok(if navigation { Mode::NoCors } else { [Mode::SameOrigin, Mode::Cors, Mode::NoCors][usize::from(r)] })
}

/// The frame's destination for its `navigation` value: a navigation's
/// is its document whatever the frame says, and any other request may
/// name any destination but a document's.
// refusing a document's destination does not protect priority, which a
// page can set through its own `priority` header; it matters once the
// destination decides Sec-Fetch-Dest or resource-policy checks
pub(crate) fn destination_of(frame: &Frame, navigation: u64) -> Result<Destination, &'static str> {
    match navigation {
        0 => match frame.get_num(tag::DESTINATION).map(Destination::from_wire) {
            None => Ok(Destination::Empty),
            Some(Some(Destination::Document | Destination::Iframe)) => Err("a document's destination on a request that is not a navigation"),
            Some(Some(d)) => Ok(d),
            Some(None) => Err("an unknown destination"),
        },
        NESTED_NAVIGATION => Ok(Destination::Iframe),
        _ => Ok(Destination::Document),
    }
}

/// The wire value of a credentials mode.
pub(crate) fn credentials_value(c: Credentials) -> u64 {
    match c {
        Credentials::Omit => 0,
        Credentials::Include => 1,
        Credentials::SameOrigin => 2,
    }
}

/// The wire value of a mode.
pub(crate) fn mode_value(m: Mode) -> u64 {
    match m {
        Mode::NoCors => 0,
        Mode::Cors => 1,
        Mode::SameOrigin => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use madcawl_net::wire::kind;

    fn with(t: u8, values: &[u64]) -> Frame {
        values.iter().fold(Frame::new(kind::FETCH), |f, &v| f.num(t, v))
    }

    #[test]
    fn the_strictest_credentials_hold_and_none_is_omit() {
        let creds = |values: &[u64]| credentials_of(&with(tag::CREDENTIALS, values));
        let (omit, same, include) = (Ok(Credentials::Omit), Ok(Credentials::SameOrigin), Ok(Credentials::Include));
        assert_eq!([creds(&[]), creds(&[1]), creds(&[1, 2]), creds(&[2, 1]), creds(&[2, 0]), creds(&[1, 0])], [omit, include, same, same, omit, omit]);
        assert!(creds(&[3]).is_err() && creds(&[1, 3]).is_err());
    }

    #[test]
    fn the_strictest_mode_holds_none_is_cors_and_a_navigation_is_no_cors() {
        let mode = |values: &[u64]| mode_of(&with(tag::MODE, values), false);
        let (no_cors, cors, same) = (Ok(Mode::NoCors), Ok(Mode::Cors), Ok(Mode::SameOrigin));
        assert_eq!([mode(&[]), mode(&[0]), mode(&[0, 1]), mode(&[1, 2]), mode(&[2, 0])], [cors, no_cors, cors, same, same]);
        assert!(mode(&[3]).is_err() && mode(&[0, 3]).is_err());
        assert_eq!(mode_of(&with(tag::MODE, &[2]), true), no_cors);
        assert_eq!(mode_of(&Frame::new(kind::FETCH), true), no_cors);
    }
}
