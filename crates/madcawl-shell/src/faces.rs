//! The faces a page is drawn with. Over CoreText they are the system's and nothing is given. Over the own
//! faces nothing is read from the system: the command line names a directory of font files (`--fonts`,
//! required) and, for any generic family, the family it stands for (`--family monospace=Ahem`); a generic
//! family left unnamed falls back to `sans-serif`'s, else to the first face found.

use std::io;
use std::path::PathBuf;

use madcawl_text::Fonts;

/// What the command line says about faces.
#[derive(Clone, Debug, Default)]
pub struct Faces {
    pub dir: Option<PathBuf>,
    /// Generic family to family, in the order given
    pub families: Vec<(String, String)>,
}

/// Whether the faces are read from font files, so that `--fonts` is required.
pub const OWN: bool = !madcawl_text::CORE_TEXT;

impl Faces {
    /// Takes option `opt` with value `v` when it is one of these: false when it is not, or is malformed,
    /// or faces are not read from files.
    pub fn option(&mut self, opt: &str, v: &str) -> bool {
        match opt {
            "--fonts" if OWN && !v.is_empty() => self.dir = Some(PathBuf::from(v)),
            "--family" if OWN => {
                let Some((g, f)) = v
                    .split_once('=')
                    .filter(|(g, f)| !g.is_empty() && !f.is_empty())
                else {
                    return false;
                };
                self.families.push((g.to_owned(), f.to_owned()));
            }
            _ => return false,
        }
        true
    }

    /// Whether every option required was given.
    pub fn complete(&self) -> bool {
        !OWN || self.dir.is_some()
    }

    /// The faces to draw with in place of a layout's own: `None` over CoreText. An error when the
    /// directory cannot be read or holds no font.
    #[cfg(all(target_os = "macos", not(feature = "own")))]
    pub fn load(&self) -> io::Result<Option<Fonts>> {
        Ok(None)
    }

    /// The faces to draw with in place of a layout's own: `None` over CoreText. An error when the
    /// directory cannot be read or holds no font.
    #[cfg(any(not(target_os = "macos"), feature = "own"))]
    pub fn load(&self) -> io::Result<Option<Fonts>> {
        let Some(dir) = &self.dir else {
            return Ok(None);
        };
        let mut fonts = Fonts::new();
        if fonts.add_dir(dir)? == 0 {
            return Err(io::Error::other(format!(
                "no font files under {}",
                dir.display()
            )));
        }
        for (g, f) in &self.families {
            if !fonts.has_family(f) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    UnknownFamily(format!("no face of the family {f} under {}", dir.display())),
                ));
            }
            fonts.set_generic(g, f);
        }
        Ok(Some(fonts))
    }
}

/// A `--family` naming a family none of the font files has.
#[derive(Debug)]
struct UnknownFamily(String);

impl std::fmt::Display for UnknownFamily {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UnknownFamily {}

/// Whether `e` is a mistake on the command line found only once the font files were read, which a
/// command reports as a usage error.
pub fn is_usage(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|i| i.is::<UnknownFamily>())
}

/// The usage line of the options, for commands that draw.
pub const USAGE: &str = if OWN {
    "       shot and render also take --fonts <dir> (required) [--family <generic>=<family>]...\n"
} else {
    ""
};
