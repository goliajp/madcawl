//! The kinds only a host and its content process exchange.

/// Host to content: open page `PAGE` at `URL` again, `WIDTH` by
/// `HEIGHT`, scrolled to `OFFSET`
pub const RESTORE: u16 = 240;
/// Host to content: the pages it holds, a line each
pub const STATE: u16 = 241;
/// Content to host: register a page's connection with the network
/// service; the host names the session's partition and answers the
/// token in `DATA`. An optional `TIMEOUT` is how many milliseconds
/// the content process waits; the host gives up when they are spent
pub const NET_REGISTER: u16 = 242;
/// Content to host: a number for a page it is opening, or an error
/// when the host holds as many pages as it may
pub const NEW_PAGE: u16 = 243;
/// Host to content: the agent's session has ended; close its pages
/// and exit
pub const END: u16 = 244;
/// Content to host: drop the registration whose token is in `DATA`,
/// one the host made for this session; `TIMEOUT` as for
/// `NET_REGISTER`
pub const NET_RELEASE: u16 = 245;
/// Content to host, unanswered: an audit line, its fields (origin,
/// action, role, name, result) as five `FIELD`s
pub const AUDIT: u16 = 246;
/// Content to host, unanswered: the display end has spoken on the
/// pane's display channel, so it holds its side, and the host lets go
/// of the copy it kept
pub const DISPLAY_HEARD: u16 = 247;
/// Host to content, a descriptor with it: the pane page's display
/// channel from now on, in place of the one before, for a display end
/// that claimed the page after the last one hung up
pub const ATTACH: u16 = 248;

/// The tag the host sets on a request naming a page another session
/// holds, which the content process then refuses as such; the host
/// strips it from what agents send
pub const FOREIGN: u8 = 250;

/// Whether an agent may send `kind`.
pub fn is_internal(kind: u16) -> bool {
    kind >= 240
}
