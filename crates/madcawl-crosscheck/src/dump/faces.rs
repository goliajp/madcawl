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
    let files = font_list(&dirs, dir.is_some())?;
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

/// The font files below `dirs` in the order their faces are added: by path, the last-resort face last.
/// With `ascii`, for a named directory whose copies two machines must read alike, a path that is not
/// plain ASCII is refused: macOS and Linux may hold the same name in different Unicode forms, which sort
/// differently, and the order decides which face a fallback takes.
#[cfg(any(not(target_os = "macos"), feature = "own"))]
fn font_list(dirs: &[&Path], ascii: bool) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for d in dirs {
        font_files(d, 4, &mut files).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    if files.is_empty() {
        let names: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
        return Err(format!("no font files in {}", names.join(", ")));
    }
    if let Some(f) = files
        .iter()
        .find(|f| ascii && !f.to_str().is_some_and(|s| s.is_ascii()))
    {
        return Err(format!(
            "{}: a font path that is not plain ASCII",
            f.display()
        ));
    }
    files.sort();
    // a face with a glyph for every character, searched last, as CoreText does
    files.sort_by_key(|f| f.file_stem().is_some_and(|s| s == "LastResort"));
    Ok(files)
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

#[cfg(all(test, any(not(target_os = "macos"), feature = "own")))]
mod tests {
    use super::*;

    fn dir(name: &str, files: &[&str]) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("madcawl-crosscheck-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("a scratch directory");
        for f in files {
            std::fs::write(d.join(f), b"").expect("a file");
        }
        d
    }

    #[test]
    fn font_files_come_in_path_order_with_the_last_resort_face_last() {
        let d = dir(
            "order",
            &["c.ttc", "LastResort.otf", "a.otf", "notes.txt", "b.ttf"],
        );
        let names: Vec<String> = font_list(&[d.as_path()], true)
            .expect("a list")
            .iter()
            .map(|f| {
                f.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .collect();
        std::fs::remove_dir_all(&d).expect("removed");
        assert_eq!(names, ["a.otf", "b.ttf", "c.ttc", "LastResort.otf"]);
    }

    #[test]
    fn a_font_name_that_is_not_ascii_is_refused() {
        let d = dir("ascii", &["a.ttf", "caf\u{e9}.ttf"]);
        let r = font_list(&[d.as_path()], true);
        let system = font_list(&[d.as_path()], false);
        std::fs::remove_dir_all(&d).expect("removed");
        assert!(r.is_err_and(|e| e.contains("not plain ASCII")));
        assert!(
            system.is_ok_and(|f| f.len() == 2),
            "the system's directories are read as they are"
        );
    }
}
