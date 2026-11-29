//! A cascade that owns its stylesheets: found the same over the same
//! parsed sheets, and restyling what it computed in place, to the
//! values a full run gives.

#[allow(dead_code)]
mod style;

use std::collections::HashMap;
use std::sync::Arc;

use madcawl_css::Encoding;
use madcawl_css::style::{Device, ElementStates, Fetched, KeptCascade, LinkKey, LinkedSheets, Scope, SheetCache, document_sheets_cached};
use madcawl_html::atom;
use style::{by_id, differences, parse, set};

struct Links(HashMap<String, Vec<u8>>);

impl LinkedSheets for Links {
    fn identity(&mut self, _: &LinkKey) -> Option<Vec<u8>> {
        None
    }

    fn fetch(&mut self, link: &LinkKey) -> Option<Fetched<'_>> {
        Some(Fetched { bytes: self.0.get(&link.href)?.as_slice().into(), identity: None })
    }
}

#[test]
fn restyles_in_place_over_the_sheets_it_owns() {
    let mut dom = parse("<!doctype html><style>.on ~ b { display: block }</style><link rel=stylesheet href=a.css><div><b id=a></b><b id=b></b><b id=c></b></div>");
    let cache = SheetCache::new(1 << 20);
    let scope = Scope { partition: 0, site: "" };
    let mut links = Links(HashMap::from([("a.css".to_owned(), b"#c { float: left }".to_vec())]));
    let d = Device::default();
    let sheets = document_sheets_cached(&dom, d, Encoding::Utf8, &mut links, &cache, scope);
    assert_eq!(sheets.len(), 2);
    let kept = KeptCascade::new(d, sheets);
    let again = document_sheets_cached(&dom, d, Encoding::Utf8, &mut links, &cache, scope);
    assert!(kept.is_over(d, &again), "the cache gives the same parsed sheets");
    assert!(!kept.is_over(Device { width: 1.0, ..d }, &again));
    assert!(!kept.is_over(d, &again[..1]));
    let mut styles = kept.compute(&dom);
    let a = by_id(&dom, "a");
    let ch = [set(&mut dom, a, atom!("class"), "on")];
    let r = kept.restyle(&dom, &mut styles, &ElementStates::new(), &ch);
    assert!(!r.full && r.styled >= 2, "{r:?}");
    assert_eq!(differences(&dom, &styles, &kept.compute(&dom)), 0);
    let arc = Arc::clone(&again[1]);
    drop((again, kept));
    assert_eq!(Arc::strong_count(&arc), 2, "the cache and this one hold it once the cascade is gone");
}
