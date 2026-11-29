//! The macro that makes the keyword-valued types (`kw.rs`, `values.rs`).

/// A keyword-valued type: its variants, how each is written, and the
/// one a lowercase keyword names.
macro_rules! keywords {
    ($(#[$m:meta])* $ty:ident { $($v:ident = $s:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $ty {
            $($v),*
        }

        impl $ty {
            pub fn css(self) -> &'static str {
                match self {
                    $($ty::$v => $s),*
                }
            }

            /// The one an ASCII-lowercase keyword names.
            pub fn from_keyword(k: &str) -> Option<$ty> {
                match k {
                    $($s => Some($ty::$v),)*
                    _ => None,
                }
            }
        }
    };
}
