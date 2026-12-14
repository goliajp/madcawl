//! Elements in any namespace, with or without a prefix. The parser and
//! most script make elements of the HTML, SVG and MathML namespaces with
//! no prefix: the node's flags hold those, and those in no namespace. A
//! prefix or another namespace goes into the node's rare data.

use madcawl_html::Namespace;
use madcawl_str::{Atom, DomString};

use crate::dom::{Dom, NodeId};
use crate::node::{NS_MASK, NodeKind};
use crate::tree::Extra;

/// The namespace of an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementNs {
    Known(Namespace),
    /// Null
    None,
    /// Any other, by its URL: never the empty string or a known one's.
    Other(Atom),
}

/// What an element's rare data holds of its name.
#[derive(Clone, Copy)]
pub(crate) struct RareName {
    /// The URL of a namespace not in the flags
    pub url: Option<Atom>,
    pub prefix: Option<Atom>,
}

impl Dom {
    /// An element named `local` with `prefix` in the namespace `url`
    /// (null for `None`), otherwise as `new_element`. The URL of another
    /// namespace and the prefix are counted against the byte limit: the
    /// DOM holds their names for as long as it lives, so a name first
    /// held here stays counted even when no element is made.
    pub fn new_element_named(&mut self, url: Option<&[u8]>, prefix: Option<&[u8]>, local: &[u8]) -> Option<NodeId> {
        let known = url.and_then(|u| {
            [Namespace::Html, Namespace::Svg, Namespace::MathMl]
                .into_iter()
                .find(|k| k.url().as_bytes() == u)
        });
        let other = url.filter(|_| known.is_none());
        let cost = other.map_or(0, <[u8]>::len) + prefix.map_or(0, <[u8]>::len);
        let held_before = |n: Option<&[u8]>| n.filter(|n| self.atoms.holds(n)).map_or(0, <[u8]>::len);
        let refund = held_before(other) + held_before(prefix);
        if !self.take(cost) {
            return None;
        }
        let ns = match (known, other) {
            (Some(k), _) => ElementNs::Known(k),
            (None, Some(u)) => ElementNs::Other(self.atoms.hold(u)),
            (None, None) => ElementNs::None,
        };
        let prefix = prefix.map(|p| self.atoms.hold(p));
        let local = self.atoms.hold(local);
        let cut = self.cut;
        let el = self.element_named(ns, prefix, local, self.doc);
        self.cut = cut;
        if el.is_none() {
            self.bytes -= refund;
        }
        el.map(NodeId::at)
    }

    pub(crate) fn element_named(&mut self, ns: ElementNs, prefix: Option<Atom>, local: Atom, owner: u32) -> Option<u32> {
        let el = match ns {
            ElementNs::Known(ns) => self.element(ns, local, owner)?,
            ElementNs::None | ElementNs::Other(_) => {
                let el = self.new_node(NodeKind::Element, owner)?;
                self.atoms.keep(local);
                let n = self.m(el);
                n.name = local.index();
                n.flags |= NS_MASK;
                el
            }
        };
        let url = match ns {
            ElementNs::Other(url) => Some(url),
            _ => None,
        };
        if url.is_some() || prefix.is_some() {
            self.rare_mut(el).extra = Some(Box::new(Extra::Name(RareName { url, prefix })));
        }
        Some(el)
    }

    fn rare_name(&self, n: NodeId) -> Option<RareName> {
        match self.rare[self.n(n.index()).rare as usize].extra.as_deref() {
            Some(Extra::Name(name)) => Some(*name),
            _ => None,
        }
    }

    /// The namespace of an element; `None` for another node.
    pub fn element_ns(&self, n: NodeId) -> Option<ElementNs> {
        if let Some(ns) = self.namespace(n) {
            return Some(ElementNs::Known(ns));
        }
        (self.kind(n) == NodeKind::Element).then(|| self.rare_name(n).and_then(|r| r.url).map_or(ElementNs::None, ElementNs::Other))
    }

    /// A number equal for two elements exactly when their namespaces
    /// are; another node's is no element's.
    pub fn namespace_key(&self, n: NodeId) -> u32 {
        match self.element_ns(n) {
            Some(ElementNs::Known(ns)) => ns as u32,
            Some(ElementNs::None) => 3,
            None => 4,
            Some(ElementNs::Other(url)) => url.index() + 5,
        }
    }

    /// The URL of an element's namespace.
    pub fn namespace_url(&self, n: NodeId) -> Option<DomString> {
        match self.element_ns(n)? {
            ElementNs::Known(ns) => Some(DomString::from_wtf8(ns.url().as_bytes())),
            ElementNs::None => None,
            ElementNs::Other(url) => Some(url.to_dom_string()),
        }
    }

    /// An element's namespace prefix.
    pub fn prefix(&self, n: NodeId) -> Option<Atom> {
        self.rare_name(n)?.prefix
    }

    /// Write element `n`'s qualified name: its local name, after its
    /// prefix and a colon when it has one.
    pub fn write_qualified_name(&self, n: NodeId, out: &mut Vec<u8>) {
        if let Some(p) = self.prefix(n) {
            p.write_wtf8(out);
            out.push(b':');
        }
        self.local_name(n).expect("an element").write_wtf8(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Rare;

    fn name(dom: &Dom, n: NodeId) -> String {
        let mut b = Vec::new();
        dom.write_qualified_name(n, &mut b);
        String::from_utf8(b).unwrap()
    }

    #[test]
    fn only_a_prefix_or_another_namespace_takes_rare_data() {
        assert_eq!(size_of::<Rare>(), 32);
        let mut dom = Dom::new();
        let html = Namespace::Html.url().as_bytes();
        let plain = dom.new_element_named(Some(html), None, b"p").unwrap();
        let null = dom.new_element_named(None, None, b"p").unwrap();
        assert_eq!((dom.n(plain.index()).rare, dom.n(null.index()).rare), (0, 0));
        let prefixed = dom.new_element_named(Some(html), Some(b"h"), b"p").unwrap();
        let other = dom.new_element_named(Some(b"urn:x"), Some(b"h"), b"p").unwrap();
        assert_eq!(dom.namespace(plain), Some(Namespace::Html));
        assert_eq!(dom.namespace(prefixed), Some(Namespace::Html));
        assert_eq!((dom.namespace(null), dom.namespace(other)), (None, None));
        assert_eq!(dom.element_ns(null), Some(ElementNs::None));
        assert_eq!(dom.element_ns(dom.document()), None);
        assert!(dom.namespace_url(null).is_none());
        assert!(dom.namespace_url(other).unwrap().eq_str("urn:x"));
        assert_eq!([plain, null, prefixed, other].map(|n| name(&dom, n)), ["p", "p", "h:p", "h:p"]);
        let same = dom.new_element_named(Some(b"urn:x"), None, b"q").unwrap();
        assert_eq!(dom.namespace_key(other), dom.namespace_key(same));
        assert_eq!(dom.namespace_key(plain), dom.namespace_key(prefixed));
        assert_ne!(dom.namespace_key(null), dom.namespace_key(other));
        assert!(dom.is_html(prefixed.index(), madcawl_str::atom!("p")));
        assert!(!dom.is_html(other.index(), madcawl_str::atom!("p")));
        assert_eq!(dom.audit().mismatches(), 0);
    }

    #[test]
    fn a_prefixed_template_and_select_keep_their_name_beside_the_rest() {
        let mut dom = Dom::new();
        let html = Namespace::Html.url().as_bytes();
        let t = dom.new_element_named(Some(html), Some(b"h"), b"template").unwrap();
        let s = dom.new_element_named(Some(html), Some(b"h"), b"select").unwrap();
        assert!(dom.contents(t).is_some());
        assert_eq!([t, s].map(|n| name(&dom, n)), ["h:template", "h:select"]);
        let copy = dom.clone_node(t, true).unwrap();
        assert!(dom.contents(copy).is_some() && dom.is_equal_node(t, copy));
        assert_eq!(dom.audit().mismatches(), 0);
    }

    #[test]
    fn a_copy_keeps_the_name_and_equality_compares_all_of_it() {
        let mut dom = Dom::new();
        let a = dom.new_element_named(Some(b"urn:x"), Some(b"a"), b"b").unwrap();
        let copy = dom.clone_node(a, false).unwrap();
        assert_eq!(name(&dom, copy), "a:b");
        assert!(dom.is_equal_node(a, copy));
        for (url, prefix) in [(Some(&b"urn:y"[..]), Some(&b"a"[..])), (Some(b"urn:x"), Some(b"c")), (Some(b"urn:x"), None), (None, None)] {
            let b = dom.new_element_named(url, prefix, b"b").unwrap();
            assert!(!dom.is_equal_node(a, b));
        }
    }

    #[test]
    fn a_freed_element_leaves_nothing_of_its_name() {
        let mut dom = Dom::new();
        let a = dom.new_element_named(Some(b"urn:x"), Some(b"a"), b"b").unwrap();
        let held = dom.hold(a);
        dom.let_go(held);
        dom.free_dead(&mut Vec::new());
        let t = dom.new_element(b"select").unwrap();
        assert_eq!(dom.n(t.index()).rare, 1, "the entry used again");
        assert_eq!(dom.prefix(t), None);
    }

    #[test]
    fn markup_takes_the_qualified_name_outside_the_parsers_namespaces() {
        let mut dom = Dom::new();
        let html = Namespace::Html.url().as_bytes();
        let div = dom.new_element(b"div").unwrap();
        let h = dom.new_element_named(Some(html), Some(b"h"), b"br").unwrap();
        let x = dom.new_element_named(Some(b"urn:x"), Some(b"a"), b"br").unwrap();
        dom.insert_node(div, h, None);
        dom.insert_node(div, x, None);
        let mut out = Vec::new();
        dom.write_html(div, false, &mut out);
        assert_eq!(String::from_utf8(out).unwrap(), "<br><a:br></a:br>");
    }

    #[test]
    fn a_context_of_another_namespace_parses_its_start_tags_into_that_namespace() {
        let mut dom = Dom::new();
        // a td of no namespace is no table cell: its tr is foreign, and b
        // breaks out of foreign content
        let td = dom.new_element_named(None, None, b"td").unwrap();
        let parsed = dom.parse_fragment(td, b"<tr><b>x</b>", false).unwrap();
        let mut out = Vec::new();
        dom.write_html(parsed.fragment, false, &mut out);
        assert_eq!(String::from_utf8(out).unwrap(), "<tr></tr><b>x</b>");
        let tr = dom.first_child(parsed.fragment).unwrap();
        let b = dom.next_sibling(tr).unwrap();
        assert_eq!(dom.element_ns(tr), Some(ElementNs::None));
        assert_eq!(dom.element_ns(b), Some(ElementNs::Known(Namespace::Html)));
        let r = dom.new_element_named(Some(b"urn:x"), None, b"r").unwrap();
        let parsed = dom.parse_fragment(r, b"<item xlink:href=a>1</item>", false).unwrap();
        let item = dom.first_child(parsed.fragment).unwrap();
        assert!(dom.namespace_url(item).unwrap().eq_str("urn:x"));
        assert_eq!((name(&dom, item), dom.prefix(item)), ("item".to_owned(), None));
        let a = dom.attributes(item).next().unwrap();
        assert_eq!(a.ns, madcawl_html::AttrNamespace::XLink);
        assert_eq!(dom.namespace_key(item), dom.namespace_key(r));
        assert_eq!(dom.audit().mismatches(), 0);
    }

    #[test]
    fn a_namespace_url_and_prefix_count_against_the_byte_limit() {
        let mut dom = Dom::with_limits(crate::Limits { bytes: 12, ..crate::Limits::default() });
        assert!(dom.new_element_named(Some(b"urn:too-long"), Some(b"p"), b"a").is_none());
        let html = Namespace::Html.url().as_bytes();
        assert!(dom.new_element_named(Some(html), None, b"a").is_some(), "a known URL is no new name");
        assert_eq!(dom.bytes(), 0);
        assert!(dom.new_element_named(Some(b"urn:x"), Some(b"p"), b"a").is_some());
        assert_eq!(dom.bytes(), 6);
        assert!(dom.new_element_named(Some(b"urn:y"), Some(b"pq"), b"a").is_none());
        assert_eq!(dom.bytes(), 6);
    }

    #[test]
    fn an_element_refused_at_the_node_limit_counts_only_the_names_it_left_held() {
        let nodes = 2 * crate::HEADROOM;
        let mut dom = Dom::with_limits(crate::Limits { nodes, ..crate::Limits::default() });
        for _ in 1..nodes {
            assert!(dom.new_fragment().is_some());
        }
        // the names are held from now on, and stay counted
        assert!(dom.new_element_named(Some(b"urn:x"), Some(b"zq"), b"a").is_none());
        assert_eq!(dom.bytes(), 7);
        assert!(dom.new_element_named(Some(b"urn:x"), Some(b"zq"), b"a").is_none());
        assert_eq!(dom.bytes(), 7, "names held already cost nothing more");
        let held = dom.atoms.len();
        for i in 0..4 {
            assert!(dom.new_element_named(Some(format!("urn:y{i}").as_bytes()), Some(b"zq"), b"a").is_none());
        }
        assert_eq!((dom.atoms.len() - held, dom.bytes()), (4, 7 + 4 * 6));
    }
}
