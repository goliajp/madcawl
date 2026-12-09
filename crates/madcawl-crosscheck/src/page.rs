//! A local page to a styled DOM, read as `madcawl-shell reftest` reads a reference test: what an XML
//! parser would change in an XHTML file first, and stylesheets read from beside it or, for a path from
//! `/`, from below the root given, never from outside it.

use std::path::{Component, Path, PathBuf};

use madcawl_css::decode_stylesheet;
use madcawl_css::style::{Device, Styles, style_document};
use madcawl_dom::Dom;
use madcawl_html::{DocumentParser, Options, Source, Step};

#[path = "../../madcawl-shell/src/reftest/xhtml.rs"]
mod xhtml;

// the largest page or stylesheet read
const MAX_FILE: u64 = 64 << 20;

fn read(p: &Path) -> std::io::Result<Vec<u8>> {
    let len = std::fs::metadata(p)?.len();
    if len > MAX_FILE {
        return Err(std::io::Error::other(format!(
            "{} is too large",
            p.display()
        )));
    }
    std::fs::read(p)
}

// `p` with `.` and `..` resolved as written, links not looked at
fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// The page at `path` parsed and styled for `device`.
pub fn load(path: &Path, root: Option<&Path>, device: Device) -> std::io::Result<(Dom, Styles)> {
    let mut bytes = read(path)?;
    if path.extension().is_some_and(|e| e == "xht" || e == "xhtml") {
        bytes = xhtml::as_html(&String::from_utf8_lossy(&bytes)).into_bytes();
    }
    let mut p = DocumentParser::new(Dom::new, Options::default(), Source::default());
    p.feed(&bytes);
    p.end();
    assert_eq!(p.run(), Step::Done, "all input was given");
    let encoding = p.encoding();
    let mut dom = p.into_sink();
    dom.trim();
    let base = path.parent().unwrap_or(Path::new("/"));
    let styles = style_document(&dom, device, &mut |href| {
        let file = href.split(['?', '#']).next().unwrap_or("");
        let p = match (file.strip_prefix('/'), root) {
            (Some(rest), Some(r)) => r.join(rest),
            (Some(_), None) => return None,
            _ if file.contains(':') || file.is_empty() => return None,
            _ => base.join(file),
        };
        if root.is_some_and(|r| !lexical(&p).starts_with(lexical(r))) {
            return None;
        }
        let b = read(&p).ok()?;
        Some(decode_stylesheet(&b, None, Some(encoding)).0)
    });
    Ok((dom, styles))
}
