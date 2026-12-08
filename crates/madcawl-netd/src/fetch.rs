//! One fetch for a content process: the request out of its frame, the
//! response back as frames. Where a navigation went is recorded with its
//! registration before its HEAD goes out, so the requests its document
//! makes next find that origin known; a navigation saved as a download
//! loaded no document, so it is not recorded.

use crate::download::{Downloads, Tee};
use crate::guard::Navigated;
use crate::{Writer, error, is_hidden_response_header, parse_url, send};
use crate::modes::{credentials_of, destination_of, mode_of};
use madcawl_net::fetch::{Redirect, Request, Sink, is_forbidden_method};
use madcawl_net::partition::PROFILE;
use madcawl_net::sock::Cancel;
use madcawl_net::wire::{BODY_CHUNK, Frame, NESTED_NAVIGATION, kind, tag};
use madcawl_net::{Client, NetError, Response};
use std::io;
use std::sync::Arc;

fn request_of(mut frame: Frame) -> Result<Request, String> {
    let url = parse_url(&frame, tag::URL).ok_or("missing or bad url")?;
    let mut req = Request::get(url);
    if let Some(m) = frame.get_str(tag::METHOD) {
        if is_forbidden_method(m) {
            return Err(format!("forbidden method {m}"));
        }
        req.method = m.to_owned();
    }
    req.headers = frame.headers();
    req.body = frame.take(tag::BODY);
    let navigation = frame.get_num(tag::NAVIGATION).unwrap_or(0);
    (req.navigation, req.nested) = (navigation != 0, navigation == NESTED_NAVIGATION);
    req.destination = destination_of(&frame, navigation)?;
    req.initiator = parse_url(&frame, tag::INITIATOR);
    req.credentials = credentials_of(&frame)?;
    req.mode = mode_of(&frame, req.navigation)?;
    req.partition = frame.get_num(tag::PARTITION).unwrap_or(PROFILE);
    req.body_origins = frame.all(tag::BODY_ORIGIN).map(|o| String::from_utf8_lossy(o).into_owned()).collect();
    req.redirect = match frame.get_num(tag::REDIRECT).unwrap_or(0) {
        1 => Redirect::Manual,
        2 => Redirect::Error,
        _ => Redirect::Follow,
    };
    Ok(req)
}

/// The response as frames: HEAD, then BODY frames of up to `BODY_CHUNK`
/// bytes as the body is decoded, then END.
struct Frames<'a> {
    w: &'a Writer,
    id: u64,
    pending: Vec<u8>,
    cancel: &'a Cancel,
}

fn io_error(e: io::Error) -> NetError {
    NetError::Io(format!("to the content process: {e}"))
}

impl Frames<'_> {
    fn flush(&mut self) -> io::Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let f = Frame::new(kind::BODY).num(tag::ID, self.id).bytes(tag::BODY, &self.pending);
        self.pending.clear();
        send(self.w, &f)
    }
}

impl Sink for Frames<'_> {
    fn head(&mut self, r: &Response) -> Result<(), NetError> {
        let mut head = Frame::new(kind::HEAD)
            .num(tag::ID, self.id)
            .num(tag::STATUS, u64::from(r.status))
            .str(tag::REASON, &r.reason);
        for u in &r.url_list {
            head = head.str(tag::URL, u.as_str());
        }
        for (n, v) in r.headers.iter().filter(|(n, _)| !is_hidden_response_header(n)) {
            head = head.header(n, v);
        }
        if r.cors {
            head = head.num(tag::CORS, 1);
        }
        send(self.w, &head).map_err(io_error)
    }

    fn body(&mut self, mut chunk: &[u8]) -> Result<(), NetError> {
        if self.cancel.is_cancelled() {
            return Err(NetError::Cancelled);
        }
        while !chunk.is_empty() {
            let n = (BODY_CHUNK - self.pending.len()).min(chunk.len());
            self.pending.extend_from_slice(&chunk[..n]);
            chunk = &chunk[n..];
            if self.pending.len() == BODY_CHUNK {
                self.flush().map_err(io_error)?;
            }
        }
        Ok(())
    }
}

/// Runs the fetch up to its last frame, END or ERROR, which is given
/// back unsent: the caller lets go of the request's admission first, so
/// the client may send its next request as soon as it reads that frame.
pub(crate) fn run_fetch(
    client: &Client,
    w: &Writer,
    id: u64,
    frame: Frame,
    cancel: Arc<Cancel>,
    downloads: Option<&Downloads>,
    navigated: Option<Navigated>,
) -> io::Result<Frame> {
    let forced = frame.get_num(tag::DOWNLOAD).unwrap_or(0) != 0;
    let mut req = match request_of(frame) {
        Ok(r) => r,
        Err(e) => return Ok(error(id, &e)),
    };
    req.cancel = Some(cancel.clone());
    let navigated = navigated.filter(|_| req.navigation).map(|n| n.nested(req.nested));
    let mut out = Frames { w, id, pending: Vec::new(), cancel: &cancel };
    let mut tee = Tee::new(&mut out, w, id, &cancel, downloads);
    // an iframe's document is never saved for being an attachment or not
    // a page: a page would save files unasked
    (tee.navigation, tee.forced, tee.navigated) = (req.navigation && !req.nested, forced, navigated.as_ref());
    let r = client.fetch_into(&req, &mut tee);
    let downloaded = match tee.finish(r) {
        Ok(d) => d,
        Err(e) => {
            if let NetError::Untrusted(reason) = &e {
                eprintln!("madcawl-netd: {}: certificate not trusted: {reason}", req.url);
            }
            return Ok(error(id, &e.to_string()));
        }
    };
    if !downloaded {
        out.flush()?;
    }
    Ok(Frame::new(kind::END).num(tag::ID, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use madcawl_net::fetch::{Credentials, Destination, Mode};

    #[test]
    fn credentials_and_mode_come_from_their_values_and_default_to_the_strictest() {
        let fetch = |creds: u64, mode: u64| request_of(Frame::new(kind::FETCH).str(tag::URL, "https://a.test/").num(tag::CREDENTIALS, creds).num(tag::MODE, mode));
        let got = |c, m| fetch(c, m).map(|r| (r.credentials, r.mode));
        assert_eq!(got(0, 0), Ok((Credentials::Omit, Mode::NoCors)));
        assert_eq!(got(1, 1), Ok((Credentials::Include, Mode::Cors)));
        assert_eq!(got(2, 2), Ok((Credentials::SameOrigin, Mode::SameOrigin)));
        assert!(fetch(3, 0).is_err() && fetch(0, 3).is_err());
        let plain = request_of(Frame::new(kind::FETCH).str(tag::URL, "https://a.test/")).unwrap();
        assert_eq!((plain.credentials, plain.mode), (Credentials::Omit, Mode::Cors));
        let nav = request_of(Frame::new(kind::FETCH).str(tag::URL, "https://a.test/").num(tag::NAVIGATION, 1).num(tag::MODE, 1)).unwrap();
        assert_eq!((nav.credentials, nav.mode, nav.nested), (Credentials::Omit, Mode::NoCors, false));
        let framed = request_of(Frame::new(kind::FETCH).str(tag::URL, "https://a.test/").num(tag::NAVIGATION, NESTED_NAVIGATION)).unwrap();
        assert_eq!((framed.navigation, framed.nested, framed.mode), (true, true, Mode::NoCors));
    }

    #[test]
    fn a_navigation_is_a_document_and_a_subresource_names_any_other_destination() {
        let fetch = |nav: u64, d: Option<Destination>| {
            let f = Frame::new(kind::FETCH).str(tag::URL, "https://a.test/").num(tag::NAVIGATION, nav);
            request_of(match d {
                Some(d) => f.num(tag::DESTINATION, d.wire()),
                None => f,
            })
            .map(|r| r.destination)
        };
        assert_eq!(fetch(1, Some(Destination::Image)), Ok(Destination::Document));
        assert_eq!(fetch(NESTED_NAVIGATION, None), Ok(Destination::Iframe));
        assert_eq!(fetch(0, None), Ok(Destination::Empty));
        assert_eq!(fetch(0, Some(Destination::Style)), Ok(Destination::Style));
        assert!(fetch(0, Some(Destination::Document)).is_err() && fetch(0, Some(Destination::Iframe)).is_err());
        let odd = Frame::new(kind::FETCH).str(tag::URL, "https://a.test/").num(tag::DESTINATION, 99);
        assert!(request_of(odd).is_err());
    }
}
