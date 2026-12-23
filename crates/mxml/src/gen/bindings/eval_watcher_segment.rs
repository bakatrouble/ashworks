//! Evaluation-part printing for FunctionReturnWatcher segments
//! (`PrefixedPrettyPrinter.java:50-107`, `EvaluationWatcher.java:46-62`):
//! bare identifiers/calls read through `target.`, `this` prints as
//! `target`, class-rooted paths and literals stay bare.

use super::super::Codegen;

impl Codegen<'_> {
    /// Evaluation part for an FR watcher: the argument list as
    /// `PrefixedPrettyPrinter` prints it (`target.` prefixes bare
    /// identifiers/calls, `this` prints as `target`, statics stay
    /// bare; `PrefixedPrettyPrinter.java:50-107`,
    /// `EvaluationWatcher.java:46-62`).
    pub(super) fn eval_watcher_segment(&self, args: &[String]) -> String {
        args.iter()
            .map(|a| self.eval_expr(a.trim()))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Reprint one string literal starting at `start` (double-quoted
    /// form; `\'` escapes fold to `'` inside single-quoted input).
    /// Returns the reprinted text and the index past the literal
    /// (or just past the quote when unterminated).
    fn eval_string_literal(chars: &[char], start: usize) -> (String, usize) {
        let quote = chars[start];
        let mut inner = String::new();
        let mut scan = start + 1;
        let mut closed = false;
        while scan < chars.len() {
            let current = chars[scan];
            if current == '\\' && scan + 1 < chars.len() {
                let escaped = chars[scan + 1];
                if quote == '\'' && escaped == '\'' {
                    inner.push('\'');
                } else {
                    inner.push('\\');
                    inner.push(escaped);
                }
                scan += 2;
                continue;
            }
            if current == quote {
                closed = true;
                break;
            }
            inner.push(current);
            scan += 1;
        }
        if !closed {
            return (quote.to_string(), start + 1);
        }
        let mut out = String::with_capacity(inner.len() + 2);
        out.push('"');
        for ch in inner.chars() {
            if ch == '"' {
                out.push('\\');
            }
            out.push(ch);
        }
        out.push('"');
        (out, scan + 1)
    }

    fn eval_expr(&self, expr: &str) -> String {
        let chars: Vec<char> = expr.chars().collect();
        let mut out = String::with_capacity(expr.len() + 8);
        let mut pos = 0usize;
        let mut prev_significant: Option<char> = None;
        while pos < chars.len() {
            let current = chars[pos];
            if current == '"' || current == '\'' {
                let (printed, next) = Self::eval_string_literal(&chars, pos);
                out.push_str(&printed);
                pos = next;
                prev_significant = Some('"');
                continue;
            }
            if current.is_ascii_alphabetic() || current == '_' || current == '$' {
                let ident_start = pos;
                while pos < chars.len()
                    && (chars[pos].is_ascii_alphanumeric()
                        || chars[pos] == '_'
                        || chars[pos] == '$')
                {
                    pos += 1;
                }
                let ident: String = chars[ident_start..pos].iter().collect();
                let after_dot = prev_significant == Some('.') || prev_significant == Some(':');
                if ident == "this" && !after_dot {
                    out.push_str("target");
                } else if after_dot
                    || matches!(
                        ident.as_str(),
                        "true" | "false" | "null" | "undefined" | "new" | "typeof"
                    )
                    || self.short_class_qname(&ident).is_some()
                {
                    out.push_str(&ident);
                } else {
                    out.push_str("target.");
                    out.push_str(&ident);
                }
                prev_significant = Some('x');
                continue;
            }
            out.push(current);
            if !current.is_whitespace() {
                prev_significant = Some(current);
            }
            pos += 1;
        }
        out
    }
}
