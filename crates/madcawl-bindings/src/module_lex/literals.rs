//! The literals of `module_lex.rs`: numbers, strings, template text and
//! regular expressions.

use super::{Kind, LexError, Lexer, Open};

impl Lexer<'_> {
    pub(super) fn number(&mut self, start: usize) {
        let radix = self.s[self.i] == b'0' && matches!(self.s.get(self.i + 1), Some(b'x' | b'X' | b'o' | b'O' | b'b' | b'B'));
        while let Some(&c) = self.s.get(self.i) {
            let exp_sign = !radix && matches!(c, b'+' | b'-') && matches!(self.s[self.i - 1], b'e' | b'E');
            if !(c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || exp_sign) {
                break;
            }
            self.i += 1;
        }
        self.push(Kind::Num, start);
    }

    pub(super) fn string(&mut self, q: u8) -> Result<(), LexError> {
        let start = self.i;
        self.i += 1;
        loop {
            match self.s.get(self.i) {
                None | Some(b'\n' | b'\r') => return Err(LexError(start)),
                Some(&c) if c == q => break,
                Some(b'\\') => self.i += if self.s[self.i + 1..].starts_with(b"\r\n") { 3 } else { 2 },
                Some(_) => self.i += 1,
            }
        }
        self.i += 1;
        Ok(())
    }

    /// The rest of a template's text from `self.i`, its first byte at `start`.
    pub(super) fn template(&mut self, start: usize) -> Result<(), LexError> {
        loop {
            match self.s.get(self.i) {
                None => return Err(LexError(start)),
                Some(b'`') => {
                    self.i += 1;
                    self.push(Kind::Template, start);
                    return Ok(());
                }
                Some(b'$') if self.s.get(self.i + 1) == Some(&b'{') => {
                    if self.open.len() >= super::MAX_DEPTH {
                        return Err(LexError(self.i));
                    }
                    self.i += 2;
                    self.push(Kind::TemplateHead, start);
                    self.open.push(Open::Subst);
                    return Ok(());
                }
                Some(b'\\') => self.i += 2,
                Some(_) => self.i += 1,
            }
        }
    }

    pub(super) fn regex(&mut self) -> Result<(), LexError> {
        let start = self.i;
        self.i += 1;
        let mut class = false;
        loop {
            match self.s.get(self.i) {
                None | Some(b'\n' | b'\r') => return Err(LexError(start)),
                Some(b'\\') => self.i += 1,
                Some(b'[') => class = true,
                Some(b']') => class = false,
                Some(b'/') if !class => break,
                Some(_) => {}
            }
            self.i += 1;
        }
        self.i += 1;
        self.name();
        Ok(())
    }
}
