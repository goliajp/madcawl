//! One document of a page: its DOM, its styles, and where its nodes are
//! in the page's viewport, laid out only once something asks where they
//! are. A new navigation makes a new one. A document whose script still
//! runs keeps its linked stylesheets' bytes, and once a turn of the
//! script ran tasks it is styled again in full, and laid out again,
//! when next read.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use madcawl_agent::{Frame, Geometry, Inputs, kind, tag};
use madcawl_css::style::{
    Device, Fetched, LinkKey, LinkedSheets, Scope, SheetCache, SheetCacheStats, Styles,
    style_document_cached,
};
use madcawl_dom::Dom;
use madcawl_html::encoding::prescan;
use madcawl_html::{Decoder, Encoding};
use madcawl_layout::Layout;
use madcawl_net::Url;
use madcawl_net::cookie::site_of;

use super::net::partition_of;
use crate::load;

/// A document parsed and waiting for its stylesheets.
pub(crate) struct Parsed {
    pub dom: Dom,
    pub encoding: Encoding,
    pub url: String,
    /// `url` has password values masked: it cannot be loaded again
    pub masked: bool,
    pub status: u16,
}

/// the stylesheets the pages of the host have parsed, shared only by the
/// pages of one agent session whose documents are of one site, bounded by
/// `SHEET_CACHE_CAP` apart from what pages hold
static SHEETS: LazyLock<SheetCache> = LazyLock::new(|| SheetCache::new(SHEET_CACHE_CAP));

/// the shared stylesheet cache's own budget, in the weight it estimates
/// (five bytes for a byte of text), apart from the pages' own memory:
/// twelve real sites (news, wikis, docs, github, youtube) hold 36 MiB of
/// it at once, 124 sheets; the largest single sheet, 3.2 MB of text,
/// weighs 15 MiB and is kept only under a quarter of the cap, so 64 MiB
/// is the least power of two that keeps such a site warm; half of it
/// drops that sheet and every open of its site parses it again, for no
/// memory a page saves, since the parse it holds is made anyway
const SHEET_CACHE_CAP: usize = 64 << 20;

/// what the shared stylesheet cache holds now, for every session, and
/// the most it holds
pub(crate) fn sheet_stats() -> (SheetCacheStats, usize) {
    (SHEETS.stats(), SHEETS.max_weight())
}

/// The site a document at `url` is of, for which pages share stylesheets:
/// the scheme and registrable domain of a web URL; for any other, its
/// scheme (every local file the host may open is the user's own).
pub(crate) fn site(url: &str) -> String {
    match Url::parse(url) {
        Ok(u) if matches!(u.scheme(), "http" | "https") => {
            format!("{}://{}", u.scheme(), site_of(u.host_str().unwrap_or("")))
        }
        Ok(u) => format!("{}:", u.scheme()),
        Err(_) => String::new(),
    }
}

/// Drops every stylesheet the cache holds; what they weighed by its
/// estimate.
pub(crate) fn drop_sheets() -> usize {
    SHEETS.clear()
}

/// Drops the stylesheets of agent session `session`, which has ended.
pub(crate) fn forget_session(session: u32) {
    SHEETS.forget(partition_of(session));
}

/// Linked stylesheets a load already holds the bytes of, by `href` and
/// CORS mode.
pub struct HeldSheets<'a>(pub &'a HashMap<LinkKey, Vec<u8>>);

impl LinkedSheets for HeldSheets<'_> {
    fn identity(&mut self, _: &LinkKey) -> Option<Vec<u8>> {
        None
    }

    fn fetch(&mut self, link: &LinkKey) -> Option<Fetched<'_>> {
        let bytes = Cow::Borrowed(self.0.get(link)?.as_slice());
        Some(Fetched { bytes, identity: None })
    }
}

/// A view request whose answer needs geometry: one of the viewport.
pub fn asks_geometry(f: &Frame) -> bool {
    f.kind == kind::READ && f.get_num(tag::SCOPE) == Some(1)
}

pub struct Doc {
    pub dom: Dom,
    pub styles: Styles,
    /// None until the first question that needs geometry (`lay_out`)
    pub geometry: Option<Geometry>,
    size: (f32, f32),
    /// How many times the document was laid out: once at most
    pub(crate) layouts: u32,
    /// The semantic tree's sequences just before the layout and once it
    /// took in the geometry (`Page::diff_floor`)
    pub laid_out_at: Option<(u64, u64)>,
    encoding: Encoding,
    /// The agent session and the URL its stylesheets are cached for
    scope: (u32, String),
    /// The linked stylesheets by `href` and CORS mode, kept while its
    /// script runs, and those its script linked that were asked for
    /// (`late_sheets.rs`)
    pub(crate) sheets: HashMap<LinkKey, Vec<u8>>,
    /// Those of them whose response was opaque (`sheet_fetch.rs`)
    pub(crate) opaque: HashSet<LinkKey>,
    pub(crate) late: super::late_sheets::LateSheets,
    /// Script changed what the styles and geometry were made from
    stale: bool,
    /// Where the dropped geometry's viewport was, for the next one
    scrolled: (f32, f32),
}

thread_local! {
    /// The time this thread spent laying documents out, in all
    static LAYOUT_TIME: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
}

/// The time the calling thread has spent laying documents out, so a
/// request can tell its own share (a connection is one thread).
pub fn layout_time() -> Duration {
    LAYOUT_TIME.get()
}

/// A response's body as a DOM: HTML as it is; plain text, as a browser
/// shows it, in a `pre`.
pub fn parse(body: &[u8], content_type: &str, charset: Option<Encoding>) -> (Dom, Encoding) {
    let essence = content_type.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    if essence != "text/plain" {
        return load::parse(body, charset);
    }
    let text = String::from_utf8_lossy(body);
    let escaped = text.replace('&', "&amp;").replace('<', "&lt;");
    load::parse(format!("<!doctype html><pre>{escaped}</pre>").as_bytes(), Some(Encoding::Utf8))
}

/// The document's bytes as WTF-8 and the encoding they were in: a UTF-8
/// byte order mark, then the transport's charset, then the prescan's
/// `meta`, then windows-1252, as the encoding sniffing algorithm has it
/// (no parse started over by a late `meta`).
pub(crate) fn decode(body: &[u8], transport: Option<Encoding>) -> (Vec<u8>, Encoding) {
    let (body, bom) = match body.strip_prefix(b"\xef\xbb\xbf") {
        Some(rest) => (rest, Some(Encoding::Utf8)),
        None => (body, None),
    };
    let enc = bom.or(transport).or_else(|| prescan(body)).unwrap_or(Encoding::Windows1252);
    let mut out = Vec::with_capacity(body.len());
    Decoder::new(enc).decode(body, &mut out, true);
    (out, enc)
}

impl Doc {
    /// Styles `dom`, a document at `url` of agent session `session`, for a
    /// viewport of `size`; a linked stylesheet comes from `links`, by its
    /// `href` as written. It is not laid out yet.
    pub fn new(
        dom: Dom,
        encoding: Encoding,
        size: (f32, f32),
        (session, url): (u32, &str),
        links: &mut dyn LinkedSheets,
    ) -> Doc {
        super::watch::stage("style");
        let site = site(url);
        let scope = Scope { partition: partition_of(session), site: &site };
        let device = Device { width: size.0 as f64, height: size.1 as f64, ..Device::default() };
        let styles = style_document_cached(&dom, device, encoding, links, &SHEETS, scope);
        let (scope, sheets) = ((session, url.to_owned()), HashMap::new());
        let late = Default::default();
        let opaque = HashSet::new();
        Doc { dom, styles, geometry: None, size, layouts: 0, laid_out_at: None, encoding, scope, sheets, opaque, late, stale: false, scrolled: (0.0, 0.0) }
    }

    /// Keep `sheets`, the linked stylesheets, and which were `opaque`, to
    /// style the document again as its script changes it; those of its
    /// markup that `failed` are not asked for again.
    pub(crate) fn keep_sheets(&mut self, sheets: HashMap<LinkKey, Vec<u8>>, opaque: HashSet<LinkKey>, failed: Vec<LinkKey>) {
        (self.sheets, self.opaque) = (sheets, opaque);
        self.late.settled(failed);
    }

    /// Script ran on the DOM: style and lay out again when next read.
    pub(crate) fn mark_stale(&mut self) {
        self.stale = true;
    }

    /// Whether script changed it since it was last styled.
    pub(crate) fn is_stale(&self) -> bool {
        self.stale
    }

    /// Style the document again, and drop its geometry, if script
    /// changed it since.
    pub(crate) fn refresh(&mut self) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        super::watch::stage("style");
        let site = site(&self.scope.1);
        let scope = Scope { partition: partition_of(self.scope.0), site: &site };
        let device = Device { width: self.size.0 as f64, height: self.size.1 as f64, ..Device::default() };
        self.styles = style_document_cached(&self.dom, device, self.encoding, &mut HeldSheets(&self.sheets), &SHEETS, scope);
        if let Some(g) = self.geometry.take() {
            self.scrolled = (g.viewport.x, g.viewport.y);
        }
    }

    /// A viewport of `size` from now on: styled and laid out again, where
    /// it was scrolled to as far as the new layout lets it.
    pub(crate) fn resize(&mut self, size: (f32, f32)) {
        if self.size != size {
            self.size = size;
            self.stale = true;
        }
    }

    /// The DOM, and the styles and geometry so far for the agent side.
    pub fn parts(&mut self) -> (&mut Dom, Inputs<'_>) {
        self.refresh();
        (&mut self.dom, Inputs { styles: Some(&self.styles), geometry: self.geometry.as_ref() })
    }

    /// The geometry, laid out now if it is not yet; true when it was.
    pub fn lay_out(&mut self) -> (&mut Geometry, bool) {
        self.refresh();
        let fresh = self.geometry.is_none();
        if fresh {
            let started = Instant::now();
            let (w, h) = self.size;
            let mut layout = Layout::new(&self.dom, &self.styles, w, h);
            let mut g = Geometry::from_layout(&mut layout, &self.styles, w, h);
            let (x, y) = std::mem::take(&mut self.scrolled);
            g.scroll_x_to(x);
            g.scroll_to(y);
            self.geometry = Some(g);
            self.layouts += 1;
            LAYOUT_TIME.set(LAYOUT_TIME.get() + started.elapsed());
        }
        (self.geometry.as_mut().expect("laid out"), fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::site;

    #[test]
    fn pages_share_stylesheets_by_site() {
        assert_eq!(site("https://www.example.co.uk/a"), "https://example.co.uk");
        assert_eq!(site("https://docs.example.co.uk/b?c"), "https://example.co.uk");
        assert_eq!(site("http://www.example.co.uk/"), "http://example.co.uk");
        assert_eq!(site("https://127.0.0.1:8080/"), "https://127.0.0.1");
        assert_eq!(site("file:///tmp/a.html"), "file:");
        assert_eq!(site("about:blank"), "about:");
    }
}
