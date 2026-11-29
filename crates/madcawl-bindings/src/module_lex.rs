//! A JavaScript tokenizer deep enough to find a module's import and
//! export declarations, `import(` and `import.meta`, and where names are
//! declared and assigned (`module_parse.rs`): comments, strings,
//! template literals with their substitutions, regular expression
//! literals told from division by the token before them, numbers, names
//! and punctuators. It validates nothing but bracket balance; the engine
//! compiles the lowered text and reports what is wrong with it.
//!
//! The one guess is a `/` after `)` or `}`: a regular expression after
//! the `)` of `if (…)`, `while (…)`, `for (…)` and `with (…)` and after a
//! block's `}`, a division otherwise. A keyword after `.` or `?.` is a
//! property name. A class body is the first `{` after `class` at its
//! bracket depth (a `{` in an unparenthesized `extends` expression is
//! taken for it). The text is compiled as a classic script, so `<!--`,
//! and `-->` first on a line, start a comment as they do there.

mod context;
mod literals;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Name,
    Punct,
    Str,
    Num,
    Regex,
    Private,
    /// A template's text up to its end (`` ` ``).
    Template,
    /// A template's text up to a substitution (`${`).
    TemplateHead,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub kind: Kind,
    pub start: u32,
    pub end: u32,
    /// Brackets open before it; a closing bracket has its opener's.
    pub depth: u16,
    /// A line break comes between it and the token before.
    pub nl: bool,
    /// What the innermost open bracket is.
    pub inside: Inside,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Inside {
    Other,
    Object,
    Class,
}

/// What an open bracket is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Block,
    Object,
    Paren,
    /// The parenthesis after `if`, `while`, `for` or `with`.
    Control,
    Square,
    /// A template's `${`.
    Subst,
    Class,
}

/// Brackets open at once: past it the source is refused.
pub(crate) const MAX_DEPTH: usize = 1024;

/// The source does not tokenize: an unterminated literal or comment, or
/// unbalanced brackets, at this byte.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LexError(pub usize);

const PUNCTS: [&str; 39] = [
    ">>>=", "...", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "=>", "==", "!=", "<=", ">=", "&&", "||",
    "??", "?.", "++", "--", "+=", "-=", "*=", "%=", "&=", "|=", "^=", "**", "<<", ">>", "/=", "{", "}", "(", ")", "[", "]",
];

/// Keywords after which an expression starts.
const BEFORE_EXPR: [&str; 15] =
    ["return", "typeof", "instanceof", "in", "new", "delete", "void", "throw", "case", "do", "else", "yield", "await", "extends", "default"];

pub(crate) fn text<'a>(src: &'a str, t: &Tok) -> &'a str {
    &src[t.start as usize..t.end as usize]
}

fn is_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b == b'$' || b == b'\\' || b >= 0x80
}

fn is_name_part(b: u8) -> bool {
    is_name_start(b) || b.is_ascii_digit()
}

struct Lexer<'a> {
    s: &'a [u8],
    src: &'a str,
    i: usize,
    toks: Vec<Tok>,
    open: Vec<Open>,
    nl: bool,
    /// What the last `)` or `}` closed.
    closed: Option<Open>,
    /// The last `class` keyword's token and the brackets open at it.
    class: Option<(usize, usize)>,
}

/// The tokens of `src`.
pub(crate) fn lex(src: &str) -> Result<Vec<Tok>, LexError> {
    let mut l = Lexer { s: src.as_bytes(), src, i: 0, toks: Vec::new(), open: Vec::new(), nl: false, closed: None, class: None };
    if let Some(end) = hashbang_end(src) {
        l.i = end;
    }
    while l.skip_space()? {
        l.token()?;
    }
    if !l.open.is_empty() {
        return Err(LexError(l.s.len()));
    }
    Ok(l.toks)
}

impl Lexer<'_> {
    /// Skip white space and comments; false at the end.
    fn skip_space(&mut self) -> Result<bool, LexError> {
        while self.i < self.s.len() {
            match self.s[self.i] {
                b'\n' | b'\r' => (self.nl, self.i) = (true, self.i + 1),
                b' ' | b'\t' | 0x0b | 0x0c => self.i += 1,
                b'/' if self.s.get(self.i + 1) == Some(&b'/') => self.line_comment(),
                b'<' if self.s[self.i..].starts_with(b"<!--") => self.line_comment(),
                b'-' if (self.nl || self.toks.is_empty()) && self.s[self.i..].starts_with(b"-->") => self.line_comment(),
                b'/' if self.s.get(self.i + 1) == Some(&b'*') => {
                    let end = self.s[self.i + 2..].windows(2).position(|w| w == b"*/").ok_or(LexError(self.i))?;
                    let body = &self.s[self.i + 2..self.i + 2 + end];
                    self.nl |= body.iter().any(|&b| b == b'\n' || b == b'\r') || contains_ls(body);
                    self.i += end + 4;
                }
                0xe2 if ls_at(&self.s[self.i..]) => (self.nl, self.i) = (true, self.i + 3),
                0xc0.. if let Some(n) = space_at(&self.src[self.i..]) => self.i += n,
                _ => return Ok(true),
            }
        }
        Ok(false)
    }

    fn line_comment(&mut self) {
        self.i = line_end(self.s, self.i);
    }

    fn push(&mut self, kind: Kind, start: usize) {
        let depth = self.open.len() as u16;
        let inside = match self.open.last() {
            Some(Open::Object) => Inside::Object,
            Some(Open::Class) => Inside::Class,
            _ => Inside::Other,
        };
        self.toks.push(Tok { kind, start: start as u32, end: self.i as u32, depth, nl: self.nl, inside });
        self.nl = false;
    }

    fn token(&mut self) -> Result<(), LexError> {
        let (start, b) = (self.i, self.s[self.i]);
        match b {
            b'"' | b'\'' => {
                self.string(b)?;
                self.push(Kind::Str, start);
            }
            b'`' => {
                self.i += 1;
                self.template(start)?;
            }
            b'0'..=b'9' => self.number(start),
            b'.' if self.s.get(self.i + 1).is_some_and(u8::is_ascii_digit) => self.number(start),
            b'#' => {
                self.i += 1;
                self.name();
                self.push(Kind::Private, start);
            }
            b'/' if self.regex_allowed() => {
                self.regex()?;
                self.push(Kind::Regex, start);
            }
            _ if is_name_start(b) => {
                self.name();
                if &self.s[start..self.i] == b"class" && !self.after_dot() {
                    self.class = Some((self.toks.len(), self.open.len()));
                }
                self.push(Kind::Name, start);
            }
            _ => self.punct(start)?,
        }
        Ok(())
    }

    fn name(&mut self) {
        while self.i < self.s.len() && is_name_part(self.s[self.i]) {
            // white space and line or paragraph separators end a name
            if self.s[self.i] >= 0xc0 && (ls_at(&self.s[self.i..]) || space_at(&self.src[self.i..]).is_some()) {
                break;
            }
            self.i += 1;
        }
    }

    fn punct(&mut self, start: usize) -> Result<(), LexError> {
        let rest = &self.src[self.i..];
        let first = self.s[self.i];
        let p = PUNCTS.iter().find(|p| p.as_bytes()[0] == first && rest.starts_with(**p)).copied();
        // `?.` before a digit is `?` then a number
        let p = p.filter(|&p| p != "?." || !self.s.get(self.i + 2).is_some_and(u8::is_ascii_digit));
        let len = p.map_or_else(|| rest.chars().next().map_or(1, char::len_utf8), str::len);
        match &rest[..len] {
            "{" => {
                let kind = if self.class_body() {
                    Open::Class
                } else if self.brace_is_block() {
                    Open::Block
                } else {
                    Open::Object
                };
                return self.push_open(kind, start, len);
            }
            "(" => {
                let control = !self.after_dot()
                    && self.toks.last().is_some_and(|t| t.kind == Kind::Name && matches!(text(self.src, t), "if" | "while" | "for" | "with"));
                return self.push_open(if control { Open::Control } else { Open::Paren }, start, len);
            }
            "[" => return self.push_open(Open::Square, start, len),
            "}" | ")" | "]" => {
                let o = self.open.pop().ok_or(LexError(start))?;
                let fits = match &rest[..1] {
                    "}" => matches!(o, Open::Block | Open::Object | Open::Subst | Open::Class),
                    ")" => matches!(o, Open::Paren | Open::Control),
                    _ => o == Open::Square,
                };
                if !fits {
                    return Err(LexError(start));
                }
                if o == Open::Subst {
                    self.i += 1;
                    return self.template(start);
                }
                self.closed = Some(o);
            }
            _ => {}
        }
        self.i += len;
        self.push(Kind::Punct, start);
        Ok(())
    }

    fn push_open(&mut self, kind: Open, start: usize, len: usize) -> Result<(), LexError> {
        if self.open.len() >= MAX_DEPTH {
            return Err(LexError(start));
        }
        self.i += len;
        self.push(Kind::Punct, start);
        self.open.push(kind);
        Ok(())
    }
}

/// Where the `#!` line `src` starts with ends, before its line break.
pub(crate) fn hashbang_end(src: &str) -> Option<usize> {
    src.starts_with("#!").then(|| line_end(src.as_bytes(), 0))
}

/// The next line terminator at or after `i`, U+2028 and U+2029 included,
/// or the end.
fn line_end(s: &[u8], mut i: usize) -> usize {
    while i < s.len() && !matches!(s[i], b'\n' | b'\r') && !ls_at(&s[i..]) {
        i += 1;
    }
    i
}

/// `b` starts with U+2028 or U+2029.
fn ls_at(b: &[u8]) -> bool {
    b.starts_with(&[0xe2, 0x80]) && matches!(b.get(2), Some(0xa8 | 0xa9))
}

/// The length of the white space other than ASCII that `s` starts
/// with: a space separator (Zs) or U+FEFF.
fn space_at(s: &str) -> Option<usize> {
    let c = s.chars().next()?;
    matches!(c, '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}').then(|| c.len_utf8())
}

fn contains_ls(b: &[u8]) -> bool {
    b.windows(3).any(|w| w[0] == 0xe2 && w[1] == 0x80 && matches!(w[2], 0xa8 | 0xa9))
}

#[cfg(test)]
mod tests;
