//! The files a reference test page reads, its stylesheets and images: a path starting with `/` from
//! below `--root`, any other relative path from beside the page, and with `--root` nothing that is not
//! below it once links and `..` are resolved.

use std::fs::File;
use std::path::{Path, PathBuf};

use crate::load::{self, MAX_FILE};

pub(super) struct Files<'b> {
    base: &'b Path,
    root: Option<PathBuf>,
    confined: bool,
}

impl<'b> Files<'b> {
    /// The files of a page in `base`; a `root` that does not resolve lets nothing be read.
    pub fn new(base: &'b Path, root: Option<&Path>) -> Files<'b> {
        Files {
            base,
            root: root.and_then(|r| r.canonicalize().ok()),
            confined: root.is_some(),
        }
    }

    /// The file `href` names, when it may be read.
    fn path(&self, href: &str) -> Option<PathBuf> {
        let file = href.split(['?', '#']).next().unwrap_or("");
        let p = match (file.strip_prefix('/'), &self.root) {
            (Some(rest), Some(r)) => r.join(rest),
            (Some(_), None) => return None,
            _ if file.contains(':') || file.is_empty() => return None,
            _ => self.base.join(file),
        };
        if !self.confined {
            return Some(p);
        }
        // the resolved path itself is opened, so a link swapped in afterwards is not followed
        let p = p.canonicalize().ok()?;
        p.starts_with(self.root.as_ref()?).then_some(p)
    }

    pub fn read(&self, href: &str) -> Option<Vec<u8>> {
        load::read_file(&self.path(href)?, MAX_FILE).ok()
    }

    pub fn open(&self, href: &str) -> Option<File> {
        load::open_regular(&self.path(href)?).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_outside_the_root_are_not_read() {
        let dir =
            std::env::temp_dir().join(format!("madcawl-reftest-files-{}", std::process::id()));
        let root = dir.join("root");
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::write(root.join("b.css"), "in").unwrap();
        std::fs::write(dir.join("out.css"), "out").unwrap();
        std::os::unix::fs::symlink(dir.join("out.css"), root.join("a/link.css")).unwrap();
        std::os::unix::fs::symlink(root.join("b.css"), root.join("a/inner.css")).unwrap();
        let a = root.join("a");
        let f = Files::new(&a, Some(&root));
        assert_eq!(f.read("../b.css").as_deref(), Some(&b"in"[..]));
        assert_eq!(f.read("/b.css?x").as_deref(), Some(&b"in"[..]));
        assert_eq!(f.read("inner.css").as_deref(), Some(&b"in"[..]));
        for href in [
            "../../out.css",
            "/../out.css",
            "link.css",
            "/a/link.css",
            "x:y",
            "",
        ] {
            assert_eq!(f.read(href), None, "{href}");
            assert!(f.open(href).is_none(), "{href}");
        }
        assert_eq!(
            Files::new(&root, Some(&dir.join("none"))).read("b.css"),
            None
        );
        // without a root, a relative path is read from beside the page
        assert_eq!(
            Files::new(&a, None).read("link.css").as_deref(),
            Some(&b"out"[..])
        );
        assert_eq!(Files::new(&root, None).read("/b.css"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
