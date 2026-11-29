//! The storage areas of the HTML Standard's Web Storage: the window's
//! `localStorage` and `sessionStorage`, each a list of key-value pairs
//! of the document's origin, kept in memory for the host's life. A host
//! holds one document, so one origin, whose areas these are. Each area
//! holds at most `MAX_UNITS` code units of keys and values together.
//!
//! The origin of a `file:` URL is opaque, but local files are what most
//! pages here are, so a `file:` document has areas too, as in Chrome,
//! Firefox and Safari. Like every area here they belong to the host
//! and its one document, so no other document sees them. A document
//! of any other opaque origin (`data:`, `about:blank`) has none; a
//! frame's window has no Storage objects yet, sandboxed or not.

use std::collections::HashMap;

use alt_url::Url;
use madcawl_str::DomString;

/// Whether a document at `url` has storage areas.
pub(crate) fn has_areas(url: &Url) -> bool {
    url.origin().is_tuple() || url.scheme() == "file"
}

/// The most UTF-16 code units of keys and values an area holds.
pub(crate) const MAX_UNITS: usize = 5 * 1024 * 1024;

/// Which of the window's two areas a Storage object is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Local,
    Session,
}

/// The two areas of the host's origin.
#[derive(Default)]
pub struct WebStorage {
    local: Area,
    session: Area,
}

impl WebStorage {
    pub(crate) fn area(&mut self, k: Kind) -> &mut Area {
        match k {
            Kind::Local => &mut self.local,
            Kind::Session => &mut self.session,
        }
    }
}

/// Setting an item would take the area past `MAX_UNITS`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Full;

/// The pairs in the order they were first set, but for a removal, which
/// moves the last pair into the gap: the order is the user agent's to
/// pick, and stays the same while nothing is added or removed.
#[derive(Default)]
pub(crate) struct Area {
    items: Vec<(DomString, DomString)>,
    at: HashMap<DomString, usize>,
    units: usize,
}

impl Area {
    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    pub(crate) fn key(&self, i: usize) -> Option<&DomString> {
        self.items.get(i).map(|(k, _)| k)
    }

    pub(crate) fn keys(&self) -> impl Iterator<Item = &DomString> {
        self.items.iter().map(|(k, _)| k)
    }

    pub(crate) fn get(&self, k: &DomString) -> Option<&DomString> {
        self.at.get(k).map(|&i| &self.items[i].1)
    }

    /// The value of `k` made `v`, unless that takes the area past its
    /// quota, which leaves it as it was.
    pub(crate) fn set(&mut self, k: DomString, v: DomString) -> Result<(), Full> {
        let old = self.at.get(&k).map_or(0, |&i| k.len() + self.items[i].1.len());
        let units = self.units - old + k.len() + v.len();
        if units > MAX_UNITS {
            return Err(Full);
        }
        self.units = units;
        match self.at.get(&k) {
            Some(&i) => self.items[i].1 = v,
            None => {
                self.at.insert(k.clone(), self.items.len());
                self.items.push((k, v));
            }
        }
        Ok(())
    }

    /// Whether `k` was there.
    pub(crate) fn remove(&mut self, k: &DomString) -> bool {
        let Some(i) = self.at.remove(k) else { return false };
        let (k, v) = self.items.swap_remove(i);
        self.units -= k.len() + v.len();
        if let Some((moved, _)) = self.items.get(i) {
            self.at.insert(moved.clone(), i);
        }
        true
    }

    pub(crate) fn clear(&mut self) {
        self.items.clear();
        self.at.clear();
        self.units = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: &str) -> DomString {
        DomString::from_wtf8(x.as_bytes())
    }

    #[test]
    fn items_are_set_replaced_and_removed_in_a_stable_order() {
        let mut a = Area::default();
        for k in ["a", "b", "c"] {
            a.set(s(k), s("1")).unwrap();
        }
        a.set(s("b"), s("22")).unwrap();
        assert_eq!(a.len(), 3);
        assert_eq!(a.get(&s("b")), Some(&s("22")));
        assert!(a.remove(&s("a")));
        assert!(!a.remove(&s("a")));
        assert_eq!(a.keys().cloned().collect::<Vec<_>>(), [s("c"), s("b")]);
        assert_eq!(a.get(&s("c")), Some(&s("1")));
        assert_eq!(a.units, 5);
        a.clear();
        assert_eq!((a.len(), a.units, a.key(0)), (0, 0, None));
    }

    #[test]
    fn a_set_past_the_quota_changes_nothing() {
        let mut a = Area::default();
        let big = DomString::from_latin1(&vec![b'x'; MAX_UNITS - 1]);
        a.set(s("k"), big.clone()).unwrap();
        assert_eq!(a.set(s("j"), s("y")), Err(Full));
        assert_eq!(a.set(s("k"), DomString::from_latin1(&vec![b'x'; MAX_UNITS])), Err(Full));
        assert_eq!(a.get(&s("k")), Some(&big));
        a.set(s("k"), s("small")).unwrap();
        a.set(s("j"), s("y")).unwrap();
        assert_eq!(a.units, 8);
    }
}
