//! The navigations a document's script asks for, followed once the turn
//! that asked ends, the last of a turn's winning: to an http or https URL
//! only, so a page from the network never opens a local file; a reload
//! or a traversal never to a URL a form with a password led to, which
//! would send the mask as the password; and at most `MAX_IN_A_ROW` in a
//! row without the agent navigating the page, so a page that reloads
//! itself forever stops. What was followed or not shows in the page's
//! request log.

use madcawl_net::Url;

use super::loader::{Loader, Stage};
use super::page::{Env, Page, Request};
use super::scripts::Scripting;

/// The most navigations script leads a page through one after another
/// with no navigation of the agent's between them.
pub const MAX_IN_A_ROW: u32 = 8;

/// A navigation a document's script asked for, which would leave the
/// document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptNavigation {
    /// To an absolute URL, as a new history entry or in place of the
    /// current one
    Go { url: String, replace: bool },
    Reload,
    /// By this many history entries
    Traverse(i32),
}

impl std::fmt::Display for ScriptNavigation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScriptNavigation::Go { url, replace: false } => write!(f, "assign {}", shown(url)),
            ScriptNavigation::Go { url, replace: true } => write!(f, "replace {}", shown(url)),
            ScriptNavigation::Reload => f.write_str("reload"),
            ScriptNavigation::Traverse(d) => write!(f, "traverse {d:+}"),
        }
    }
}

/// The longest URL the request log shows of a navigation.
const MAX_SHOWN: usize = 2048;

fn shown(url: &str) -> std::borrow::Cow<'_, str> {
    if url.len() <= MAX_SHOWN {
        return url.into();
    }
    let end = (0..=MAX_SHOWN).rev().find(|&i| url.is_char_boundary(i)).unwrap_or(0);
    format!("{}…", &url[..end]).into()
}

const MASKED: &str = "its URL came from a form with a password, which is not sent again";

impl Page {
    /// Follows the navigation script asked for, if any.
    pub(crate) fn follow_script_navigation(&mut self, env: &Env) {
        let Some(n) = self.loader.take_navigation() else { return };
        let followed = self.script_request(&n).and_then(|r| {
            let row = self.script_navs;
            self.goto(r, env)?;
            self.script_navs = row + 1;
            Ok(())
        });
        let line = match followed {
            Ok(()) => format!("navigation: {n}"),
            Err(why) => format!("navigation not followed: {n}: {why}"),
        };
        self.log.script(line);
    }

    fn script_request(&self, n: &ScriptNavigation) -> Result<Request, String> {
        if self.script_navs >= MAX_IN_A_ROW {
            return Err(format!("script led the page through {MAX_IN_A_ROW} navigations in a row"));
        }
        // while the document loads, its entry is the one its load goes to
        let current = match self.loader.stage {
            Stage::Scripts(_) => self.going_to,
            _ => Some(self.at),
        };
        let (url, entry) = match n {
            ScriptNavigation::Go { url, replace } => (url.clone(), current.filter(|_| *replace)),
            ScriptNavigation::Reload => {
                let (url, masked) = self.loader.script_document().ok_or("no document to reload")?;
                if masked {
                    return Err(MASKED.into());
                }
                (url.to_owned(), current)
            }
            ScriptNavigation::Traverse(d) => {
                let i = usize::try_from(self.at as i64 + i64::from(*d)).ok().filter(|&i| i < self.history.len());
                let i = i.ok_or("no history entry there")?;
                if self.history[i].masked {
                    return Err(MASKED.into());
                }
                (self.history[i].url.clone(), Some(i))
            }
        };
        let url = Url::parse(&url).map_err(|e| format!("not a URL: {e:?}"))?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(format!("`{}:` URLs are not followed from script", url.scheme()));
        }
        Ok(Request::get(url, entry))
    }
}

impl Loader {
    /// The script of the document loading, or else of the one loaded.
    fn script(&self) -> Option<&Scripting> {
        match (&self.stage, &self.live) {
            (Stage::Scripts(s), _) | (_, Some(s)) => Some(s),
            _ => None,
        }
    }

    /// The URL of the document whose script runs, and whether what a
    /// form sent is masked in it.
    fn script_document(&self) -> Option<(&str, bool)> {
        self.script().map(|s| (s.url.as_str(), s.masked))
    }

    /// Whether that script asked for a navigation not followed yet.
    pub(crate) fn navigation_asked(&self) -> bool {
        self.script().is_some_and(|s| s.navigation.is_some())
    }

    fn take_navigation(&mut self) -> Option<ScriptNavigation> {
        match (&mut self.stage, &mut self.live) {
            (Stage::Scripts(s), _) | (_, Some(s)) => s.navigation.take(),
            _ => None,
        }
    }
}
