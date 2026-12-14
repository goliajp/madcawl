//! DOM bindings: the interfaces of `idl/` made script objects, generic
//! over the engine interface, so the same code is compiled for each
//! engine.
//!
//! A node's wrapper is made the first time script reads the node and
//! kept in the node's wrapper word. Listeners are member handles in a
//! side table by node index; on an engine that keeps wrappers by reach
//! they live beside the node's wrapper and go with it. The counts on
//! nodes follow the DOM's rules; [`DomHost::settle`] passes on what
//! changed (wrappers gone, nodes freed, nodes left holding cycles), and
//! [`DomHost::collect`] runs the engine's cycle collector by deadline.

mod abort;
mod abort_any;
mod args;
mod attr;
mod attr_owned;
mod base64;
mod blob_urls;
mod console;
mod convert;
mod computed_style;
mod cookie;
mod elements;
mod css_props;
mod describe;
mod dict;
mod event;
mod event_kinds;
mod event_loop;
mod fetch_body;
mod fetch_call;
mod fetches;
mod fire;
mod fixed;
mod frame_load;
mod frame_wrappers;
mod frame_window;
mod frames;
mod geometry;
mod header_list;
mod gc;
mod holds;
mod host;
mod host_engine;
mod illegal;
mod impls;
mod listeners;
mod link_load;
mod lists;
mod markup_sheets;
mod media;
mod module_lex;
mod module_link;
mod module_lower;
mod module_names;
mod module_order;
mod module_parse;
mod module_scan;
mod module_script;
mod modules;
mod mutation;
mod mutation_keep;
mod mutation_queue;
mod nav;
mod notes;
mod observe;
mod observe_io;
mod observe_ro;
mod objects;
mod parse;
mod pipe;
mod random;
mod readable;
mod readable_reader;
mod report;
mod script_api;
mod script_run;
mod scripts;
mod sheet_parts;
mod sheets;
mod shell;
mod side;
mod side_members;
mod side_ops;
mod side_wrap;
mod storage;
mod stream_react;
mod stream_setup;
mod streams;
mod style_attr;
mod trees;
mod url_parts;
mod user_timing;
mod view;
mod window_lookup;
mod window;
mod window_events;
mod window_messages;
mod writable;
mod writable_close;
mod writable_writer;
mod worker_global;
mod worker_messages;
mod workers;
mod xhr;
mod xhr_http;

#[rustfmt::skip]
mod generated;

pub use console::ConsoleCall;
pub use convert::Thrown;
pub use madcawl_css::style::{Cors, Device, LinkKey};
pub use madcawl_html::Encoding;
pub use cookie::CookieStore;
pub use event_loop::{Clock, EventLoop};
pub use fetches::{Credentials, FetchRequest, FetchResponse, Mode, Redirect};
pub use frames::FrameRequest;
pub use gc::NodeOps;
pub use generated::{DOMExceptionClass, DocumentClass, ElementClass, EventClass, EventTargetClass, NodeClass};
pub use side::SideRef;
pub use side_ops::SideOps;
pub use host::DomHost;
pub use nav::Navigation;
pub use notes::{MAX_NOTES, Note};
pub use report::ScriptError;
pub use parse::Loader;
