//! `console.error`, `console.warn`, `console.info` and `console.log` of
//! the window: each call is kept as a note for the embedder (`notes.rs`),
//! with its level, beside the exceptions nothing caught, since a page that
//! catches an error itself (an error boundary) often says so only there.
//! The arguments are read as an uncaught exception is, through the
//! engine's builtins and without running page code: a string as it is,
//! an Error object as its `name: message`, with its stack kept, any other
//! object as `describe.rs` reads it. A first string's `%s`, `%o`, `%O`,
//! `%d`, `%i`, `%f` take the arguments after it in turn and `%c` takes one
//! and writes nothing, as the Console Standard formats; the rest follow,
//! joined by spaces. Each note is at most `MAX_TEXT` long with one stack,
//! the first argument's that has one. Whether a call is kept
//! (`DomHost::console_kept`) is decided before its arguments are read, so
//! that a call past `MAX_CONSOLE_NOTES` costs a count. The console's other
//! methods (`debug`, `trace`, `dir`, `table`, `group` and the rest) are
//! the engine's and leave no note.

use madcawl_js::{Bound, Ctx, Engine, HostFn, Key, Owned, ValueKind};
use madcawl_str::DomString;

use crate::host::DomHost;
use crate::notes::Note;
use crate::report::ScriptError;
use crate::shell;

/// The longest text of one note kept, in chars.
const MAX_TEXT: usize = 1024;
/// The most arguments of one call read.
const MAX_ARGS: usize = 16;
/// The most console notes among the notes at once.
pub(crate) const MAX_CONSOLE_NOTES: usize = 16;

/// A `console.error`, `console.warn`, `console.info` or `console.log` call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsoleCall {
    /// `error`, `warn`, `info` or `log`
    pub level: &'static str,
    pub text: String,
    /// The stack of the first Error argument that has one; empty when none
    pub stack: String,
}

impl<E: Engine> DomHost<E> {
    /// Puts `error`, `warn`, `info` and `log` on the window's `console`,
    /// made when the engine has none.
    pub(crate) fn install_console(&mut self, e: &mut E, global: E::Value) {
        let key = DomString::from_wtf8(b"console");
        let mut console = e.get(self, global, Key::Str(&key));
        if !matches!(e.kind(console.get()), ValueKind::Object) {
            e.release(console);
            console = e.new_object(self.realm);
            assert!(e.set(self, global, Key::Str(&key), console.get()), "setting console on the global object");
        }
        let methods: [(&'static str, HostFn); 4] =
            [("error", error_abi::<E>), ("warn", warn_abi::<E>), ("info", info_abi::<E>), ("log", log_abi::<E>)];
        for (name, f) in methods {
            // SAFETY: each reads its context as E and DomHost<E>
            let bound = unsafe { Bound::<HostFn, E, DomHost<E>>::host_fn(f) };
            let v = e.new_function(self.realm, name, 0, bound, 0);
            assert!(e.set(self, console.get(), Key::Str(&DomString::from_wtf8(name.as_bytes())), v.get()), "setting console.{name}");
            e.release(v);
        }
        e.release(console);
    }

    fn console_call(&mut self, e: &mut E, level: &'static str, args: &[E::Value]) {
        if !self.console_kept(level) {
            return;
        }
        let read: Vec<ScriptError> = args.iter().take(MAX_ARGS).map(|&a| self.describe(e, self.realm, a)).collect();
        let stack = read.iter().find(|r| !r.stack.is_empty()).map_or_else(String::new, |r| r.stack.clone());
        let first = args.first().is_some_and(|&a| matches!(e.kind(a), ValueKind::String));
        let text = format_call(&read, first);
        self.note(Note::Console(ConsoleCall { level, text, stack }));
    }
}

/// The text of a call whose arguments read as `read`, the first a format
/// string when `first`.
fn format_call(read: &[ScriptError], first: bool) -> String {
    let mut out = String::new();
    let mut rest = read.iter().map(|r| r.message.as_str());
    if first && let Some(f) = rest.next() {
        let mut chars = f.chars().peekable();
        while let Some(c) = chars.next() {
            match (c, chars.peek()) {
                ('%', Some('s' | 'o' | 'O' | 'd' | 'i' | 'f')) => {
                    chars.next();
                    out.push_str(rest.next().unwrap_or(""));
                }
                ('%', Some('c')) => {
                    chars.next();
                    rest.next();
                }
                ('%', Some('%')) => {
                    chars.next();
                    out.push('%');
                }
                _ => out.push(c),
            }
        }
    }
    for r in rest {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(r);
    }
    if let Some((cut, _)) = out.char_indices().nth(MAX_TEXT) {
        out.truncate(cut);
        out.push('…');
    }
    out
}

fn error<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    h.console_call(e, "error", args);
    crate::convert::plain::<E>(E::undefined())
}

fn warn<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    h.console_call(e, "warn", args);
    crate::convert::plain::<E>(E::undefined())
}

fn info<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    h.console_call(e, "info", args);
    crate::convert::plain::<E>(E::undefined())
}

fn log<E: Engine>(e: &mut E, h: &mut DomHost<E>, _: u64, _: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    h.console_call(e, "log", args);
    crate::convert::plain::<E>(E::undefined())
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn error_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { shell::op_data(ctx, this, argv, argc, error::<E>) }
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn warn_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { shell::op_data(ctx, this, argv, argc, warn::<E>) }
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn info_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { shell::op_data(ctx, this, argv, argc, info::<E>) }
}

// SAFETY: called as a host function made for E and DomHost<E>
unsafe extern "C" fn log_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 {
    unsafe { shell::op_data(ctx, this, argv, argc, log::<E>) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arg(message: &str) -> ScriptError {
        ScriptError { message: message.into(), source: String::new(), line: 0, column: 0, stack: String::new() }
    }

    #[test]
    fn a_first_string_formats_the_arguments_after_it() {
        let read = [arg("%o\n\n%s %c%d%% x"), arg("Error: boom"), arg("in App"), arg("color: red"), arg("7"), arg("extra")];
        assert_eq!(format_call(&read, true), "Error: boom\n\nin App 7% x extra");
        assert_eq!(format_call(&read[1..3], false), "Error: boom in App");
        assert_eq!(format_call(&[arg("%s")], true), "");
        let long = "y".repeat(MAX_TEXT + 5);
        assert_eq!(format_call(&[arg(&long)], false).chars().count(), MAX_TEXT + 1);
    }
}
