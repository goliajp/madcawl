//! A pane page: one page a display end asked for, in a content process
//! of its own that draws it on a display channel straight to the
//! display end. The host opens it as it opens an agent session's page
//! (page numbers, audit lines, network registrations alike) and keeps
//! nothing of the pixels. A pane whose content process ends is gone:
//! the display end is told, and opens it again if it wants it. A display
//! end that claims the pane after the last one hung up is given a new
//! display channel to the same content process (`attach`).

use std::os::fd::{AsFd as _, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;

use madcawl_agent::{Frame, kind, tag};
use madcawl_wire::host::PaneOpen;

use super::Proxy;
use crate::serve::link::internal;
use crate::serve::{Shared, code, error_frame};

pub(crate) struct Pane<'a> {
    proxy: Proxy<'a>,
    pub page: u32,
}

/// A display channel: the host's end, kept until the content process
/// hears from the display end on it, and the display end's.
fn channel() -> Result<(OwnedFd, OwnedFd, OwnedFd), String> {
    let (ours, theirs) = UnixStream::pair().map_err(|e| format!("no display channel: {e}"))?;
    let ours = OwnedFd::from(ours);
    let kept = ours.try_clone().map_err(|e| format!("no display channel: {e}"))?;
    Ok((kept, ours, OwnedFd::from(theirs)))
}

impl<'a> Pane<'a> {
    /// Opens the page `o` asks for as session `id`'s, in a content process
    /// started for it; the pane, and the display end's side of its
    /// display channel. The refusal when it cannot open.
    pub fn open(id: u32, shared: &'a Shared, o: &PaneOpen) -> Result<(Pane<'a>, OwnedFd), Frame> {
        if shared.config.isolate.is_none() {
            return Err(error_frame(code::NOT_ALLOWED, "pane pages need a host started with --isolate"));
        }
        let (kept, ours, theirs) = channel().map_err(|e| error_frame(code::IO, &e))?;
        let mut proxy = Proxy::new(id, shared);
        proxy.display_end = Some(kept);
        proxy.display = Some(theirs);
        let f = Frame::new(kind::OPEN)
            .str(tag::URL, &o.url)
            .num(tag::WIDTH, o.width.into())
            .num(tag::HEIGHT, o.height.into());
        let r = proxy.forward(&f);
        let page = match (r.kind, r.get_num(tag::PAGE)) {
            (kind::OPENED, Some(p)) if proxy.child.is_some() => p as u32,
            _ => {
                proxy.end();
                return Err(match r.kind {
                    kind::ERROR => r,
                    _ => error_frame(code::IO, "the pane's content process did not open the page"),
                });
            }
        };
        proxy.log("pane-open", "ok");
        Ok((Pane { proxy, page }, ours))
    }

    /// A new display channel to the page's content process, in place of
    /// the one before; the display end's side of it. How it failed, when
    /// the process did not take it: the pane is to be ended.
    pub fn attach(&mut self) -> Result<OwnedFd, String> {
        let (kept, ours, theirs) = channel()?;
        let p = &mut self.proxy;
        let mut c = p.child.take().ok_or("the content process has ended")?;
        let wait = p.shared.config.hang;
        let r = c.ask_with(&Frame::new(internal::ATTACH), Some(theirs.as_fd()), wait, &mut |q| p.answer(q));
        p.child = Some(c);
        drop(theirs);
        match r {
            Ok(r) if r.kind == kind::RESULT => {
                p.display_end = Some(kept);
                p.log("pane-claim", "ok");
                Ok(ours)
            }
            Ok(r) => Err(r.get_str(tag::TEXT).unwrap_or("the content process refused the channel").to_owned()),
            Err(fault) => Err(p.ended(fault)),
        }
    }

    /// The content process's channel, while it runs.
    pub fn fd(&self) -> Option<RawFd> {
        self.proxy.child.as_ref().map(super::Content::fd)
    }

    pub fn pid(&self) -> i32 {
        self.proxy.child.as_ref().map_or(0, super::Content::pid)
    }

    /// Reads what the content process said while idle; how it ended,
    /// once it has, which ends the pane.
    pub fn spoke(&mut self) -> Option<String> {
        let p = &mut self.proxy;
        let Some(mut c) = p.child.take() else { return Some("the content process has ended".into()) };
        let ended = c.idle_read(&mut |q| p.answer(q));
        match ended {
            None => {
                p.child = Some(c);
                None
            }
            Some(how) => {
                p.log("pane-lost", &how);
                eprintln!("madcawl-shell: pane p{} of session {}: the content process ended ({how})", self.page, p.id);
                Some(how)
            }
        }
    }

    /// Closes the page and ends its content process.
    pub fn end(mut self) {
        self.proxy.end();
    }
}
