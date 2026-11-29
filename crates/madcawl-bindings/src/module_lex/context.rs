//! What the tokens before a place in `module_lex.rs` say about it: a
//! property name, a class body, a regular expression or a block.

use super::{BEFORE_EXPR, Kind, Lexer, Open, text};

impl Lexer<'_> {
    /// Whether the last token is a property name after `.` or `?.`.
    pub(super) fn after_dot(&self) -> bool {
        let n = self.toks.len();
        n >= 2 && self.toks[n - 2].kind == Kind::Punct && matches!(text(self.src, &self.toks[n - 2]), "." | "?.")
    }

    /// Whether a `{` here opens the body of the last `class`: it is the
    /// first `{` at the class keyword's depth, and the keyword is followed
    /// by a name or this brace.
    pub(super) fn class_body(&mut self) -> bool {
        let Some((k, depth)) = self.class else { return false };
        if depth != self.open.len() {
            return false;
        }
        self.class = None;
        self.toks.get(k + 1).is_none_or(|t| t.kind == Kind::Name)
    }

    /// Whether a `/` here starts a regular expression.
    pub(super) fn regex_allowed(&self) -> bool {
        let Some(t) = self.toks.last() else { return true };
        let s = text(self.src, t);
        match t.kind {
            Kind::Name => BEFORE_EXPR.contains(&s) && !self.after_dot(),
            Kind::Punct => match s {
                ")" => self.closed == Some(Open::Control),
                "}" => matches!(self.closed, Some(Open::Block | Open::Class)),
                "]" | "++" | "--" => false,
                _ => true,
            },
            Kind::TemplateHead => true,
            _ => false,
        }
    }

    /// Whether a `{` here opens a block rather than an object literal.
    pub(super) fn brace_is_block(&self) -> bool {
        let Some(t) = self.toks.last() else { return true };
        let s = text(self.src, t);
        match t.kind {
            Kind::Name => !BEFORE_EXPR.contains(&s) || matches!(s, "do" | "else"),
            Kind::Punct => matches!(s, ";" | "{" | "}" | ")" | "=>"),
            Kind::TemplateHead => false,
            _ => true,
        }
    }
}
