//! The faces the drawing tests give the own faces, which read nothing from the system: the font files
//! under `MADCAWL_TEST_FONTS`, `sans-serif` mapped to `MADCAWL_TEST_FAMILY` when set; on macOS, without
//! them, Helvetica from the system's font directory. Over CoreText nothing is given.

#![allow(dead_code)]

use madcawl_shell::faces::{Faces, OWN};

/// The directory and generic family mapping of the test faces.
pub fn faces() -> Faces {
    if !OWN {
        return Faces::default();
    }
    if let Some(dir) = std::env::var_os("MADCAWL_TEST_FONTS") {
        let families = std::env::var("MADCAWL_TEST_FAMILY")
            .map(|f| vec![("sans-serif".to_owned(), f)])
            .unwrap_or_default();
        return Faces {
            dir: Some(dir.into()),
            families,
        };
    }
    if !cfg!(target_os = "macos") {
        panic!("the own faces need MADCAWL_TEST_FONTS, a directory of font files");
    }
    // a directory holding only Helvetica, so that loading it reads one file
    let dir = std::env::temp_dir().join("madcawl-test-fonts-helvetica");
    let link = dir.join("Helvetica.ttc");
    if !link.exists() {
        std::fs::create_dir_all(&dir).expect("the font directory");
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("/System/Library/Fonts/Helvetica.ttc", &link);
    }
    Faces {
        dir: Some(dir),
        families: vec![("sans-serif".to_owned(), "Helvetica".to_owned())],
    }
}

/// [`faces`] as command line options.
pub fn args() -> Vec<String> {
    let f = faces();
    let mut v = Vec::new();
    if let Some(d) = f.dir {
        v.extend(["--fonts".to_owned(), d.to_string_lossy().into_owned()]);
    }
    for (g, fam) in f.families {
        v.extend(["--family".to_owned(), format!("{g}={fam}")]);
    }
    v
}
