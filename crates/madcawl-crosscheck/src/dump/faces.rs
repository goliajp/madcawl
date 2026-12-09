//! The faces a dump draws with.
//!
//! Over the own faces: every font file of the system's font directories, or, when a directory is named
//! (`--fonts`), the font files below it alone, so that two machines given copies of the same files draw
//! with the same faces; then the files named (`--font`). Where the system has no font directories (Linux)
//! the directory must be named. The generic families are mapped to the families CoreText maps them to.
//! Over CoreText: the files named, registered for this process; a directory is not taken.

use std::path::{Path, PathBuf};

use madcawl_text::Fonts;

#[cfg(all(target_os = "macos", not(feature = "own")))]
#[path = "../../../madcawl-shell/src/reftest/font.rs"]
mod font;

/// The font directories the own faces are read from when none is named.
#[cfg(any(not(target_os = "macos"), feature = "own"))]
const SYSTEM_DIRS: [&str; 2] = ["/System/Library/Fonts", "/Library/Fonts"];

/// The families searched first for a character a face lacks, the one CoreText most often takes for
/// the default serif face first; after them every face in path order, the last-resort face last.
#[cfg(any(not(target_os = "macos"), feature = "own"))]
const FALLBACK: [&str; 1] = ["Times New Roman"];

/// The families CoreText gives the generic families; the own faces are given the same.
#[cfg(any(not(target_os = "macos"), feature = "own"))]
const GENERICS: [(&str, &str); 5] = [
    ("serif", "Times"),
    ("sans-serif", "Helvetica"),
    ("monospace", "Menlo"),
    ("cursive", "Apple Chancery"),
    ("fantasy", "Papyrus"),
];

/// The faces of the own build: those of `dir` (else the system's) and the files `extra`.
#[cfg(any(not(target_os = "macos"), feature = "own"))]
pub(super) fn load(extra: &[PathBuf], dir: Option<&Path>) -> Result<Fonts, String> {
    let dirs: Vec<&Path> = match dir {
        Some(d) => vec![d],
        None if cfg!(target_os = "macos") => SYSTEM_DIRS.iter().map(Path::new).collect(),
        None => return Err("--fonts <dir> is needed: this system's fonts are not read".to_owned()),
    };
    let mut files = Vec::new();
    for d in &dirs {
        font_files(d, 4, &mut files).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    if files.is_empty() {
        let names: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
        return Err(format!("no font files in {}", names.join(", ")));
    }
    files.sort();
    // a face with a glyph for every character, searched last, as CoreText does
    files.sort_by_key(|f| f.file_stem().is_some_and(|s| s == "LastResort"));
    let mut fonts = Fonts::new();
    for f in &files {
        fonts
            .add_file(f)
            .map_err(|e| format!("{}: {e}", f.display()))?;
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
    for (g, fam) in GENERICS {
        fonts.set_generic(g, fam);
    }
    fonts.set_fallback(&FALLBACK);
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

// the font files below `dir`, `depth` levels down at most; a directory that cannot be read is an error
#[cfg(any(not(target_os = "macos"), feature = "own"))]
fn font_files(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            if depth > 0 {
                font_files(&p, depth - 1, out)?;
            }
        } else if p.extension().is_some_and(|x| {
            ["ttf", "otf", "ttc", "otc"]
                .iter()
                .any(|k| x.eq_ignore_ascii_case(k))
        }) {
            out.push(p);
        }
    }
    Ok(())
}
