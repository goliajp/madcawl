//! Putting the three files in place: each is written under a temporary name, then all are renamed, `.json`
//! last. A process killed between two renames leaves a `.png` or a `.webp` without the `.json`, so a
//! `.json` under its final name is the one sign that all three are whole.

use std::io;
use std::path::Path;

use super::Rendered;
use crate::limits;

/// The final and the temporary name of each file, in the order they are renamed into place.
fn outputs(prefix: &str, pid: u32) -> [(String, String); 3] {
    ["png", "webp", "json"].map(|ext| {
        (
            format!("{prefix}.{ext}"),
            format!("{prefix}.{ext}.{pid}.tmp"),
        )
    })
}

/// Writes each file under its temporary name, registering the name with `register` before creating it;
/// on an error removes all of them.
fn write_temporaries(
    names: &[(String, String); 3],
    bytes: [&[u8]; 3],
    register: impl Fn(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let written = names.iter().zip(bytes).try_for_each(|((_, tmp), b)| {
        register(Path::new(tmp))?;
        std::fs::write(tmp, b)
    });
    if written.is_err() {
        for (_, tmp) in names {
            let _ = std::fs::remove_file(tmp);
        }
    }
    written
}

fn rename_into_place(names: &[(String, String)]) -> io::Result<()> {
    names
        .iter()
        .try_for_each(|(name, tmp)| std::fs::rename(tmp, name))
}

/// Writes the three files under temporary names, registered to be removed if a limit is reached, then
/// renames them into place.
pub fn write_outputs(prefix: &str, r: &Rendered) -> io::Result<()> {
    let names = outputs(prefix, std::process::id());
    write_temporaries(
        &names,
        [&r.png, &r.webp, r.json.as_bytes()],
        limits::remove_on_limit,
    )?;
    limits::finishing();
    rename_into_place(&names)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("madcawl-write-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn listing(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    const BYTES: [&[u8]; 3] = [b"p", b"w", b"j"];

    #[test]
    fn before_the_renames_only_temporary_names_exist() {
        let dir = scratch("tmp");
        let names = outputs(dir.join("page").to_str().unwrap(), 7);
        write_temporaries(&names, BYTES, |_| Ok(())).unwrap();
        assert_eq!(
            listing(&dir),
            ["page.json.7.tmp", "page.png.7.tmp", "page.webp.7.tmp"]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // a kill after each rename: the `.json` appears only with the other two, and before it a `.png` or a
    // `.webp` can stand without it
    #[test]
    fn the_json_is_renamed_last() {
        let left: [&[&str]; 4] = [
            &["page.json.7.tmp", "page.png.7.tmp", "page.webp.7.tmp"],
            &["page.json.7.tmp", "page.png", "page.webp.7.tmp"],
            &["page.json.7.tmp", "page.png", "page.webp"],
            &["page.json", "page.png", "page.webp"],
        ];
        for (k, want) in left.iter().enumerate() {
            let dir = scratch(&format!("rename{k}"));
            let names = outputs(dir.join("page").to_str().unwrap(), 7);
            write_temporaries(&names, BYTES, |_| Ok(())).unwrap();
            rename_into_place(&names[..k]).unwrap();
            assert_eq!(listing(&dir), *want, "after {k} renames");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_failed_write_leaves_no_file() {
        let dir = scratch("fail");
        let names = outputs(dir.join("page").to_str().unwrap(), 7);
        let refused = write_temporaries(&names, BYTES, |p| {
            if p.to_string_lossy().contains(".json.") {
                return Err(io::Error::other("no slot"));
            }
            Ok(())
        });
        assert!(refused.is_err());
        assert!(listing(&dir).is_empty(), "{:?}", listing(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
