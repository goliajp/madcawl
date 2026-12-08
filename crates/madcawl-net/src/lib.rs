//! The network stack the network process runs: URLs (`alt-url`), DNS
//! through the system's dnssd, TCP with deadlines, TLS 1.3 and 1.2
//! (`torajs-tls`) with the system's trust verdicts, HTTP/1.1
//! (`torajs-http1`) over a bounded keep-alive pool, HTTP/2 (`grpcx-h2`'s
//! frames and HPACK) on one connection per origin that offers it, gzip and deflate
//! (`torajs-flate`) with an output cap, a bounded cookie jar and bounded
//! cookie partitions beside it, redirects and fetch's main flow, and
//! the frames the network process speaks to content processes.

pub mod connect;
pub mod cookie;
pub mod data_url;
pub mod decode;
pub mod dns;
pub mod error;
pub mod fetch;
pub mod h2;
pub mod http1;
pub mod partition;
pub mod pool;
pub mod psl;
pub mod sock;
pub mod stream;
pub mod submit;
pub mod tls;
pub mod trust;
pub mod wire;

pub use alt_url::Url;
pub use error::NetError;
pub use fetch::{Client, Config, Redirect, Request, Response, USER_AGENT};
