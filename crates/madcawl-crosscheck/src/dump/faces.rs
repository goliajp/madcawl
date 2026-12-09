//! The faces a dump draws with.
//!
//! Over the own faces: the system's faces as madcawl-text gives them on macOS (its font directories and
//! PingFang), or, when a directory is named (`--fonts`), the font files below it alone, so that two machines
//! given copies of the same files draw with the same faces; then the files named (`--font`). Where the
//! system has no font directories (Linux) the directory must be named. The generic families and fallback
//! order are those CoreText has, as madcawl-text sets them. Over CoreText: the files named, registered for
//! this process; a directory is not taken.

use std::path::{Path, PathBuf};

use madcawl_text::Fonts;

#[cfg(all(target_os = "macos", not(feature = "own")))]
#[path = "../../../madcawl-shell/src/reftest/font.rs"]
mod font;

/// The faces of the own build: those of `dir` (else the system's) and the files `extra`.
#[cfg(any(not(target_os = "macos"), feature = "own"))]
pub(super) fn load(extra: &[PathBuf], dir: Option<&Path>) -> Result<Fonts, String> {
    use madcawl_text::system;
    let mut fonts = Fonts::new();
    match dir {
        Some(d) => {
            for f in system::font_list(&[d], true)? {
                fonts
                    .add_file(&f)
                    .map_err(|e| format!("{}: {e}", f.display()))?;
            }
            system::set_families(&mut fonts);
        }
        #[cfg(target_os = "macos")]
        None => {
            system::add_system(&mut fonts)?;
        }
        #[cfg(not(target_os = "macos"))]
        None => return Err("--fonts <dir> is needed: this system's fonts are not read".to_owned()),
    }
    for f in extra {
        if fonts
            .add_file(f)
            .map_err(|e| format!("{}: {e}", f.display()))?
            == 0
        {
            return Err(format!("{} holds no font", f.display()));
        }
    }
    Ok(fonts)
}

/// CoreText's faces, with the files `extra` registered for this process.
#[cfg(all(target_os = "macos", not(feature = "own")))]
pub(super) fn load(extra: &[PathBuf], dir: Option<&Path>) -> Result<Fonts, String> {
    if dir.is_some() {
        return Err("--fonts is for the own build".to_owned());
    }
    for f in extra {
        if !font::register_font(f) {
            return Err(format!("cannot register the font {}", f.display()));
        }
    }
    Ok(Fonts::new())
}
