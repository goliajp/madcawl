//! Fetch's main flow for network requests: one HTTP/1.1 exchange per hop
//! over the pool, cookies read and stored at each hop, redirects followed
//! with the method rewriting the Fetch standard asks for, and the body
//! decoded as it arrives.

mod destination;
mod exchange;
mod forbidden;
mod hop;
mod policy;
mod redirect;

pub use destination::{Destination, PRIORITIES};
pub use forbidden::{is_forbidden, is_forbidden_method, normalize_method};
pub use hop::Sink;
pub use policy::{Credentials, Mode, is_safelisted, is_simple};

use hop::Hop;
use redirect::{redirect_url, rewrite_for_redirect};

use crate::cookie::{CookieJar, JarLimits};
use crate::dns::DnsCache;
use crate::error::NetError;
use crate::partition::{self, PROFILE, PartitionId, Partitions, SharedJar};
use crate::pool::{Pool, PoolLimits};
use crate::sock::Cancel;
use crate::trust::{Trust, TrustSource};
use alt_url::Url;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The User-Agent every request carries, which a document's
/// `navigator.userAgent` reads too.
pub const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) madcawl/0.0.1";

#[derive(Clone, Debug)]
pub struct Config {
    pub dns_timeout: Duration,
    /// the TCP connect of a new connection; a wait for a pool slot is
    /// bounded only by `request_timeout`
    pub connect_timeout: Duration,
    /// how long one read or write may block
    pub io_timeout: Duration,
    /// how long a whole request may take, redirects included
    pub request_timeout: Duration,
    pub max_redirects: usize,
    /// the body as sent, and after content decoding
    pub max_body: usize,
    pub max_decoded: usize,
    pub dns_cache: usize,
    pub pool: PoolLimits,
    pub jar: JarLimits,
    /// cookie partitions open at a time, and each one's jar
    pub partitions: usize,
    pub partition_jar: JarLimits,
    pub trust: TrustSource,
    pub user_agent: String,
}

/// The default cap on a response body's bytes.
pub const MAX_BODY: usize = 64 << 20;

impl Default for Config {
    fn default() -> Self {
        Config {
            dns_timeout: Duration::from_secs(10),
            connect_timeout: Duration::from_secs(15),
            io_timeout: Duration::from_secs(30),
            request_timeout: Duration::from_secs(300),
            max_redirects: 20,
            max_body: MAX_BODY,
            max_decoded: 128 << 20,
            dns_cache: 256,
            pool: PoolLimits::default(),
            jar: JarLimits::default(),
            partitions: 32,
            partition_jar: JarLimits { per_domain: 180, total: 500 },
            trust: TrustSource::System,
            user_agent: USER_AGENT.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Redirect {
    #[default]
    Follow,
    /// hand the redirect response back as it is
    Manual,
    Error,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub method: String,
    pub url: Url,
    /// headers from the requester; the forbidden ones are dropped
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Option<Vec<u8>>,
    /// a navigation, a top-level one unless `nested`
    pub navigation: bool,
    /// what the response is for; it sets the priority asked of the server
    pub destination: Destination,
    /// a navigation of an iframe: its cookies are those of a request of
    /// its initiator's, never a top-level navigation's
    pub nested: bool,
    /// the document that made the request, a URL of an opaque origin
    /// (`about:blank`) for one whose origin is opaque; `None` for the user
    pub initiator: Option<Url>,
    pub credentials: Credentials,
    pub mode: Mode,
    /// the cookie jar it reads and stores: the client's own (`PROFILE`)
    /// or an open partition's
    pub partition: PartitionId,
    pub redirect: Redirect,
    /// when not empty, the only origins (as `Url::origin` writes them)
    /// a redirect may carry the body to
    pub body_origins: Vec<String>,
    /// ends the request early, its socket operations included
    pub cancel: Option<Arc<Cancel>>,
}

impl Request {
    pub fn get(url: Url) -> Self {
        Request {
            method: "GET".into(),
            url,
            headers: Vec::new(),
            body: None,
            navigation: true,
            destination: Destination::Document,
            nested: false,
            initiator: None,
            credentials: Credentials::Include,
            mode: Mode::NoCors,
            partition: PROFILE,
            redirect: Redirect::Follow,
            body_origins: Vec::new(),
            cancel: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub reason: String,
    /// every URL the request went to, the final one last
    pub url_list: Vec<Url>,
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Vec<u8>,
    /// It passed the CORS check: a hop of a CORS request went to another
    /// origin than the initiator's, even if a later redirect came back
    pub cors: bool,
}

impl Response {
    pub fn url(&self) -> &Url {
        self.url_list.last().expect("at least the request url")
    }

    pub fn header(&self, name: &str) -> Option<&[u8]> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_slice())
    }
}

pub fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The network state one network process owns: the DNS cache, the
/// connection pool, the cookie jar, the cookie partitions and the trust
/// verdicts, all bounded.
pub struct Client {
    pub config: Config,
    dns: DnsCache,
    pool: Pool,
    jar: SharedJar,
    partitions: Partitions,
    trust: Arc<Trust>,
}

impl Client {
    pub fn new(config: Config) -> Self {
        Client {
            dns: DnsCache::new(config.dns_cache),
            pool: Pool::new(config.pool),
            jar: Arc::new(Mutex::new(CookieJar::new(config.jar))),
            partitions: Partitions::new(config.partitions, config.partition_jar),
            trust: Arc::new(Trust::new(config.trust.clone())),
            config,
        }
    }

    pub fn jar(&self) -> &Mutex<CookieJar> {
        &self.jar
    }

    pub fn partitions(&self) -> &Partitions {
        &self.partitions
    }

    /// The jar of `partition`: the client's own for `PROFILE`, `None` for
    /// a partition that is not open.
    pub fn jar_of(&self, partition: PartitionId) -> Option<SharedJar> {
        match partition {
            PROFILE => Some(self.jar.clone()),
            p => self.partitions.get(p),
        }
    }

    pub fn pool(&self) -> &Pool {
        &self.pool
    }

    pub fn dns(&self) -> &DnsCache {
        &self.dns
    }

    /// The cookie jar; a lock poisoned by a panic elsewhere is taken over,
    /// since every change to the jar leaves it consistent.
    pub fn lock_jar(&self) -> MutexGuard<'_, CookieJar> {
        partition::lock(&self.jar)
    }

    /// The whole response, its body decoded and held in memory up to the
    /// configured caps.
    pub fn fetch(&self, req: &Request) -> Result<Response, NetError> {
        struct Collect(Option<Response>);
        impl Sink for Collect {
            fn head(&mut self, r: &Response) -> Result<(), NetError> {
                self.0 = Some(r.clone());
                Ok(())
            }
            fn body(&mut self, chunk: &[u8]) -> Result<(), NetError> {
                if let Some(r) = &mut self.0 {
                    r.body.extend_from_slice(chunk);
                }
                Ok(())
            }
        }
        let mut c = Collect(None);
        self.fetch_into(req, &mut c)?;
        Ok(c.0.expect("the head comes before a successful end"))
    }

    /// Fetches `req`, handing the final response's head and then its
    /// decoded body to `sink` as they arrive; the body is never held whole.
    pub fn fetch_into(&self, req: &Request, sink: &mut dyn Sink) -> Result<(), NetError> {
        if is_forbidden_method(&req.method) {
            return Err(NetError::Refused(format!("forbidden method {}", req.method)));
        }
        let jar = self.jar_of(req.partition).ok_or_else(|| NetError::Refused(format!("no cookie partition {}", req.partition)))?;
        let deadline = Instant::now() + self.config.request_timeout;
        let mut url = req.url.clone();
        let mut method = normalize_method(&req.method);
        let mut body = req.body.as_deref();
        let mut headers: Vec<(String, Vec<u8>)> =
            req.headers.iter().filter(|(n, v)| !is_forbidden(n, v)).cloned().collect();
        let priority = req.destination.priority_header();
        let mut url_list = vec![url.clone()];
        let mut tainted = false;
        let mut cors = false;
        let mut left = false;
        loop {
            policy::may_go(req, &url, deadline)?;
            policy::check_hop(req, &url, &method, &headers)?;
            cors |= policy::starts_cors(req, &url);
            left |= policy::leaves(req, &url);
            let checked = cors.then(|| policy::checked_origin(req, tainted));
            let credentials = policy::with_cookies(req, &url, left);
            let cookie = credentials.then(|| partition::lock(&jar).header(&url, policy::site_context(req, &url, &method), now_secs())).flatten();
            let origin = policy::origin_header(req, &method, tainted, cors);
            let extra = exchange::Extra { cookie: cookie.as_deref(), origin: origin.as_deref(), body, priority: priority.as_deref(), deadline, cancel: req.cancel.as_ref() };
            let mut hop =
                Hop { client: self, jar: &jar, req, url: &url, url_list: &url_list, method: &method, credentials, cors: checked.as_deref(), sink: &mut *sink, decoder: None, delivered: false };
            let raw = self.exchange(&method, &url, &headers, extra, &mut hop)?;
            if hop.delivered {
                let Hop { decoder, sink, .. } = hop;
                return match decoder {
                    Some(mut d) => d.finish(&mut |b| sink.body(b)),
                    None => Ok(()),
                };
            }
            if req.redirect == Redirect::Error {
                return Err(NetError::Refused("redirect with redirect mode error".into()));
            }
            if url_list.len() > self.config.max_redirects {
                return Err(NetError::TooManyRedirects);
            }
            let loc = String::from_utf8_lossy(raw.head.header("location").unwrap_or_default()).into_owned();
            let next = redirect_url(&url, &loc)?;
            rewrite_for_redirect(raw.head.status, &mut method, &mut body, &mut headers);
            let to = next.origin().ascii_serialization();
            if body.is_some() && !req.body_origins.is_empty() && !req.body_origins.contains(&to) {
                return Err(NetError::Refused(format!("a redirect would send the request body on to {to}, an origin not approved for it")));
            }
            if next.origin().ascii_serialization() != url.origin().ascii_serialization() {
                headers.retain(|(n, _)| !n.eq_ignore_ascii_case("authorization"));
            }
            tainted |= policy::taints(req, &url, &next);
            url = next;
            url_list.push(url.clone());
        }
    }
}
