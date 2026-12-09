//! The faces CoreText is given on macOS, given to the own faces: the font files of the system's font
//! directories and the PingFang font asset, with the generic families and the fallback order CoreText has,
//! so that a page lays out over the same faces either way. Off macOS the same files can be read from a
//! copy ([`font_list`]) and given the same families ([`set_families`]).

use super::Fonts;
use std::path::{Path, PathBuf};

/// The font directories of macOS read by [`add_system`].
pub const SYSTEM_DIRS: [&str; 2] = ["/System/Library/Fonts", "/Library/Fonts"];

/// The families CoreText gives the generic families.
pub const GENERICS: [(&str, &str); 7] = [
    ("serif", "Times"),
    ("sans-serif", "Helvetica"),
    ("monospace", "Menlo"),
    ("cursive", "Apple Chancery"),
    ("fantasy", "Papyrus"),
    ("system-ui", "System Font"),
    ("ui-monospace", ".SF NS Mono"),
];

/// The families searched first for a character a face lacks, the faces CoreText most often takes: Times New
/// Roman for the default serif face, PingFang SC for Han; after them every face in the order added.
pub const FALLBACK: [&str; 2] = ["Times New Roman", "PingFang SC"];

/// Maps the generic families as CoreText does and sets its fallback order.
pub fn set_families(fonts: &mut Fonts) {
    for (g, fam) in GENERICS {
        fonts.set_generic(g, fam);
    }
    fonts.set_fallback(&FALLBACK);
}

/// Adds the faces of the system's font directories and of PingFang, the last-resort face last, and sets
/// the families as CoreText has them; how many faces were added.
#[cfg(target_os = "macos")]
pub fn add_system(fonts: &mut Fonts) -> Result<usize, String> {
    let dirs: Vec<&Path> = SYSTEM_DIRS.iter().map(Path::new).collect();
    let mut files = font_list(&dirs, false)?;
    // the asset is not under the font directories: it goes after their faces, before the last-resort face
    let last = files.len() - usize::from(files.last().is_some_and(|f| is_last_resort(f)));
    files.insert(last, pingfang(Path::new("/System/Library/AssetsV2"))?);
    let mut added = 0;
    for f in &files {
        added += fonts
            .add_file(f)
            .map_err(|e| format!("{}: {e}", f.display()))?;
    }
    set_families(fonts);
    Ok(added)
}

/// The font files below `dirs` in the order their faces are added: by path, the last-resort face last.
/// With `ascii`, for a named directory whose copies two machines must read alike, a path that is not plain
/// ASCII is refused: macOS and Linux may hold the same name in different Unicode forms, which sort
/// differently, and the order decides which face a fallback takes.
pub fn font_list(dirs: &[&Path], ascii: bool) -> Result<Vec<PathBuf>, String> {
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
    files.sort_by_key(|f| is_last_resort(f));
    Ok(files)
}

fn is_last_resort(f: &Path) -> bool {
    f.file_stem().is_some_and(|s| s == "LastResort")
}

// the font files below `dir`, `depth` levels down at most; a directory that cannot be read is an error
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

/// PingFang, CoreText's fallback face for Han, which macOS keeps as a downloaded font asset under `assets`.
/// The asset directories are named by hash, not version, so more than one copy that differ is an error
/// rather than a guess; copies that are the same file give the first by path.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn pingfang(assets: &Path) -> Result<PathBuf, String> {
    let read = |d: &Path| std::fs::read_dir(d).map_err(|e| format!("{}: {e}", d.display()));
    let mut found = Vec::new();
    for e in read(assets)? {
        let d = e.map_err(|e| e.to_string())?.path();
        if !d
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("com_apple_MobileAsset_Font"))
        {
            continue;
        }
        for a in read(&d)? {
            let f = a
                .map_err(|e| e.to_string())?
                .path()
                .join("AssetData/PingFang.ttc");
            if f.is_file() {
                found.push(f);
            }
        }
    }
    found.sort();
    let Some(first) = found.first() else {
        return Err(format!(
            "no PingFang.ttc among the font assets in {}",
            assets.display()
        ));
    };
    if found.len() > 1 {
        let bytes = |f: &Path| std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()));
        let a = bytes(first)?;
        for f in &found[1..] {
            if bytes(f)? != a {
                let names: Vec<String> = found.iter().map(|f| f.display().to_string()).collect();
                return Err(format!("PingFang.ttc copies differ: {}", names.join(", ")));
            }
        }
    }
    Ok(first.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str, files: &[&str]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("madcawl-text-{name}-{}", std::process::id()));
        for f in files {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().expect("a parent")).expect("a scratch directory");
            std::fs::write(p, f.as_bytes()).expect("a file");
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

    #[test]
    fn pingfang_copies_that_differ_are_refused_and_equal_ones_give_the_first() {
        let p = "AssetData/PingFang.ttc";
        let same = dir(
            "pf-same",
            &[
                "com_apple_MobileAsset_Font8/b.asset/AssetData/PingFang.ttc",
                "com_apple_MobileAsset_Font8/a.asset/AssetData/PingFang.ttc",
                "com_apple_MobileAsset_Other/c.asset/AssetData/PingFang.ttc",
            ],
        );
        // the file bytes are the path written, so rewrite the second to match the first
        let a = same.join("com_apple_MobileAsset_Font8/a.asset").join(p);
        let b = same.join("com_apple_MobileAsset_Font8/b.asset").join(p);
        std::fs::write(&b, std::fs::read(&a).expect("a")).expect("b");
        let got = pingfang(&same);
        let differ = dir(
            "pf-differ",
            &[
                "com_apple_MobileAsset_Font7/a.asset/AssetData/PingFang.ttc",
                "com_apple_MobileAsset_Font8/b.asset/AssetData/PingFang.ttc",
            ],
        );
        let refused = pingfang(&differ);
        let none = pingfang(&differ.join("com_apple_MobileAsset_Font7"));
        std::fs::remove_dir_all(&same).expect("removed");
        std::fs::remove_dir_all(&differ).expect("removed");
        assert_eq!(got, Ok(a));
        assert!(refused.is_err_and(|e| e.contains("copies differ")));
        assert!(none.is_err_and(|e| e.contains("no PingFang.ttc")));
    }
}
