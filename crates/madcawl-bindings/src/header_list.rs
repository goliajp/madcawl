//! The Fetch Standard's header list and its guard, as a Headers object,
//! a Request's and a Response's hold it: names compared ASCII
//! case-insensitively, values normalized, and the guard deciding which
//! headers script may set. At most `MAX_HEADERS` entries are kept.

use crate::xhr_http::{is_forbidden_header, is_safelisted_request_header, is_token, is_value, normalize};

/// The most headers one list holds; adding past it is a TypeError.
pub(crate) const MAX_HEADERS: usize = 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Guard {
    None,
    Request,
    RequestNoCors,
    Response,
    Immutable,
}

/// Why a change was refused: the TypeError's message.
pub(crate) struct Refused(pub &'static str);

#[derive(Clone)]
pub(crate) struct HeaderList {
    pub list: Vec<(String, Vec<u8>)>,
    pub guard: Guard,
}

/// A checked name and normalized value, or what is wrong with them.
fn checked(name: &[u8], value: &[u8]) -> Result<(String, Vec<u8>), Refused> {
    let value = normalize(value);
    if !is_token(name) {
        return Err(Refused("a header name is not a token"));
    }
    if !is_value(value) {
        return Err(Refused("a header value holds NUL, CR or LF"));
    }
    Ok((String::from_utf8(name.to_vec()).expect("a token is ASCII"), value.to_vec()))
}

impl HeaderList {
    pub(crate) fn new(guard: Guard) -> Self {
        HeaderList { list: Vec::new(), guard }
    }

    fn has_name(&self, name: &str) -> bool {
        self.list.iter().any(|(n, _)| n.eq_ignore_ascii_case(name))
    }

    /// Whether the guard drops a change of `name` to `value` silently;
    /// an immutable list refuses it.
    fn ignored(&self, name: &str, value: &[u8]) -> Result<bool, Refused> {
        match self.guard {
            Guard::Immutable => Err(Refused("the headers are immutable")),
            Guard::Request => Ok(is_forbidden_header(name, value)),
            Guard::RequestNoCors => Ok(is_forbidden_header(name, value) || !is_safelisted_request_header(name, value)),
            Guard::Response => Ok(name.eq_ignore_ascii_case("set-cookie") || name.eq_ignore_ascii_case("set-cookie2")),
            Guard::None => Ok(false),
        }
    }

    pub(crate) fn append(&mut self, name: &[u8], value: &[u8]) -> Result<(), Refused> {
        let (name, value) = checked(name, value)?;
        if self.ignored(&name, &value)? {
            return Ok(());
        }
        if self.list.len() >= MAX_HEADERS {
            return Err(Refused("too many headers"));
        }
        // an existing name keeps the case it was first given in
        let name = self.list.iter().find(|(n, _)| n.eq_ignore_ascii_case(&name)).map_or(name, |(n, _)| n.clone());
        self.list.push((name, value));
        Ok(())
    }

    pub(crate) fn set(&mut self, name: &[u8], value: &[u8]) -> Result<(), Refused> {
        let (name, value) = checked(name, value)?;
        if self.ignored(&name, &value)? {
            return Ok(());
        }
        match self.list.iter().position(|(n, _)| n.eq_ignore_ascii_case(&name)) {
            Some(i) => {
                self.list[i].1 = value;
                let mut k = i + 1;
                while k < self.list.len() {
                    if self.list[k].0.eq_ignore_ascii_case(&name) { self.list.remove(k); } else { k += 1; }
                }
                Ok(())
            }
            None => self.append(name.as_bytes(), &value),
        }
    }

    pub(crate) fn delete(&mut self, name: &[u8]) -> Result<(), Refused> {
        if !is_token(name) {
            return Err(Refused("a header name is not a token"));
        }
        let name = String::from_utf8(name.to_vec()).expect("a token is ASCII");
        if self.ignored(&name, b"")? || (self.guard == Guard::RequestNoCors && !is_safelisted_name(&name)) {
            return Ok(());
        }
        self.list.retain(|(n, _)| !n.eq_ignore_ascii_case(&name));
        Ok(())
    }

    pub(crate) fn get(&self, name: &[u8]) -> Result<Option<Vec<u8>>, Refused> {
        if !is_token(name) {
            return Err(Refused("a header name is not a token"));
        }
        Ok(crate::xhr_http::header(&self.list, &String::from_utf8_lossy(name)))
    }

    pub(crate) fn has(&self, name: &[u8]) -> Result<bool, Refused> {
        if !is_token(name) {
            return Err(Refused("a header name is not a token"));
        }
        Ok(self.has_name(&String::from_utf8_lossy(name)))
    }

    pub(crate) fn set_cookies(&self) -> Vec<Vec<u8>> {
        self.list.iter().filter(|(n, _)| n.eq_ignore_ascii_case("set-cookie")).map(|(_, v)| v.clone()).collect()
    }

    /// The standard's sort and combine: names lowercased and sorted, the
    /// values of a name joined by `, `, but each `Set-Cookie` its own.
    pub(crate) fn sorted(&self) -> Vec<(String, Vec<u8>)> {
        let mut names: Vec<String> = self.list.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
        names.sort();
        names.dedup();
        let mut out = Vec::with_capacity(names.len());
        for n in names {
            if n == "set-cookie" {
                out.extend(self.set_cookies().into_iter().map(|v| (n.clone(), v)));
            } else {
                let v = crate::xhr_http::header(&self.list, &n).expect("a listed name");
                out.push((n, v));
            }
        }
        out
    }
}

/// The names a no-cors request may remove: those it may set.
fn is_safelisted_name(name: &str) -> bool {
    ["accept", "accept-language", "content-language", "content-type"].iter().any(|n| n.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(h: &HeaderList) -> String {
        h.sorted().iter().map(|(n, v)| format!("{n}={}", String::from_utf8_lossy(v))).collect::<Vec<_>>().join(";")
    }

    #[test]
    fn appends_sets_and_combines() {
        let mut h = HeaderList::new(Guard::None);
        h.append(b"X-B", b" 1 ").ok().unwrap();
        h.append(b"x-b", b"2").ok().unwrap();
        h.append(b"Set-Cookie", b"a").ok().unwrap();
        h.append(b"set-cookie", b"b").ok().unwrap();
        h.append(b"A", b"").ok().unwrap();
        assert_eq!(names(&h), "a=;set-cookie=a;set-cookie=b;x-b=1, 2");
        h.set(b"X-b", b"3").ok().unwrap();
        assert_eq!(h.get(b"X-B").ok().unwrap(), Some(b"3".to_vec()));
        assert_eq!(h.list[0].0, "X-B", "the first spelling stays");
        h.delete(b"set-COOKIE").ok().unwrap();
        assert!(!h.has(b"set-cookie").ok().unwrap());
        assert!(h.append(b"a b", b"x").is_err() && h.append(b"a", b"x\ny").is_err() && h.get(b"").is_err());
    }

    #[test]
    fn guards_drop_or_refuse() {
        let mut r = HeaderList::new(Guard::Request);
        r.append(b"Cookie", b"x").ok().unwrap();
        r.append(b"X-Ok", b"1").ok().unwrap();
        assert_eq!(names(&r), "x-ok=1");
        let mut s = HeaderList::new(Guard::Response);
        s.append(b"Set-Cookie", b"x").ok().unwrap();
        assert!(s.list.is_empty());
        let mut n = HeaderList::new(Guard::RequestNoCors);
        n.append(b"X-No", b"1").ok().unwrap();
        n.append(b"Accept", b"*/*").ok().unwrap();
        assert_eq!(names(&n), "accept=*/*");
        let mut i = HeaderList::new(Guard::Immutable);
        assert!(i.append(b"a", b"b").is_err() && i.delete(b"a").is_err());
    }
}
