//! Cast and call-result memberaccess sources (Java
//! `CallExpressionNode` cast branch (`:304-357`: a callee whose
//! ref type name equals its name is a cast — no
//! `FunctionReturnWatcher`, arguments keep the watcher list) and
//! `BinaryExpressionNode` `as` casts (`:279-302`: no watcher-list
//! reset across `as`)). A trailing member access on a cast result
//! resolves segments on the cast type; on a plain call result the
//! `FunctionReturnWatcher` gains the trailing segment as a child
//! (so it writes even without events/style,
//! `FunctionReturnWatcher.java:43-46`), and the trailing receiver
//! type is the callee's declared return type
//! (`pushSrcType`/`getRef`, `:1054-1062,1214-1242`).

use super::super::Codegen;
use super::watchers::split_top_level;
use super::xml_path::find_matching_close;

/// Builtin callee names that are also class names (cast targets).
const TYPE_BUILTINS: &[&str] = &[
    "Array", "Boolean", "int", "Number", "Object", "String", "uint", "XML", "XMLList",
];

/// A parsed cast primary plus the suffix text after it.
pub(super) struct CastPrefix {
    pub(super) ty: String,
    pub(super) inner: String,
    pub(super) rest: String,
}

/// One suffix token after a cast/call primary.
#[derive(Debug, Clone)]
pub(super) enum SuffixTok {
    Seg(String),
    Index(String),
    Call(String, Vec<String>),
}

/// Parse `path(args…)rest` at the start of `source`: callee path,
/// top-level arguments, and the remaining suffix text.
pub(super) fn parse_call_head(source: &str) -> Option<(String, Vec<String>, String)> {
    let open = source.find('(')?;
    let path = source[..open].trim();
    if path.is_empty()
        || !path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '.' | ':'))
    {
        return None;
    }
    let close = find_matching_close(source, open, '(', ')')?;
    let inner = &source[open + 1..close];
    let args = if inner.trim().is_empty() {
        Vec::new()
    } else {
        split_top_level(inner, ',')?
    };
    Some((path.to_string(), args, source[close + 1..].to_string()))
}

/// Split on the top-level ` as ` operator (outside strings and
/// brackets): `(inner, type-text)`.
fn split_as(s: &str) -> Option<(&str, &str)> {
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let mut depth = 0i32;
    let mut in_str: Option<char> = None;
    let mut i = 0usize;
    while i < chars.len() {
        let (byte_pos, c) = chars[i];
        if let Some(q) = in_str {
            if c == '\\' {
                i += 2;
                continue;
            }
            if c == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        match c {
            '"' | '\'' => in_str = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => {
                if depth == 0 && s[byte_pos..].starts_with(" as ") {
                    return Some((&s[..byte_pos], &s[byte_pos + 4..]));
                }
            }
        }
        i += 1;
    }
    None
}

/// Strip redundant whole-expression parentheses (the Java AST's
/// `ListNode` wrapper is transparent to the evaluator).
pub(super) fn unwrap_parens(s: &str) -> &str {
    let mut t = s.trim();
    while t.starts_with('(') && find_matching_close(t, 0, '(', ')') == Some(t.len() - 1) {
        t = t[1..t.len() - 1].trim();
    }
    t
}

impl Codegen<'_> {
    /// Cast target type for a callee path, when Java's cast branch
    /// applies (identifier ref type name == identifier name: a
    /// builtin type name, an imported/document class, or a dotted
    /// class the model knows).
    pub(super) fn cast_type_for(&self, path: &str) -> Option<String> {
        if TYPE_BUILTINS.contains(&path) {
            return Some(path.to_string());
        }
        if path.contains('.') || path.contains("::") {
            let q = path.replace("::", ".");
            let known = self
                .opts
                .component_model
                .as_ref()
                .is_some_and(|m| m.class_exists(&q) || m.component_info(&q).is_some());
            return known.then_some(q);
        }
        self.short_class_qname(path)
    }

    fn resolve_cast_type(&self, raw: &str) -> Option<String> {
        let t = raw.trim();
        if t == "*" {
            return Some("*".to_string());
        }
        let valid = !t.is_empty()
            && t.split('.').all(|seg| {
                !seg.is_empty()
                    && seg
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
            });
        if !valid {
            return None;
        }
        Some(self.resolve_type_name(t))
    }

    /// Parse a cast primary at the start of `source` (call-cast,
    /// parenthesized `as`, or a bare whole-source `as`).
    pub(super) fn parse_cast_prefix(&self, source: &str) -> Option<CastPrefix> {
        let s = source.trim();
        if s.starts_with('(') {
            let close = find_matching_close(s, 0, '(', ')')?;
            let (inner, ty_str) = split_as(&s[1..close])?;
            let ty = self.resolve_cast_type(ty_str)?;
            return Some(CastPrefix {
                ty,
                inner: inner.trim().to_string(),
                rest: s[close + 1..].to_string(),
            });
        }
        if let Some((path, args, rest)) = parse_call_head(s)
            && args.len() == 1
            && let Some(ty) = self.cast_type_for(&path)
        {
            return Some(CastPrefix {
                ty,
                inner: args.into_iter().next().unwrap_or_default(),
                rest,
            });
        }
        let (inner, ty_str) = split_as(s)?;
        let ty = self.resolve_cast_type(ty_str)?;
        let inner = inner.trim();
        if !is_single_primary(inner) {
            return None;
        }
        Some(CastPrefix {
            ty,
            inner: inner.to_string(),
            rest: String::new(),
        })
    }

    /// Parse suffix tokens (`.seg`, `[idx]`, `.method(args…)`).
    pub(super) fn parse_suffixes(rest: &str) -> Option<Vec<SuffixTok>> {
        let s = rest.trim();
        let mut toks = Vec::new();
        let mut pos = 0usize;
        while pos < s.len() {
            if s[pos..].starts_with('.') {
                pos += 1;
                let start = pos;
                while pos < s.len()
                    && (s.as_bytes()[pos].is_ascii_alphanumeric()
                        || matches!(s.as_bytes()[pos], b'_' | b'$'))
                {
                    pos += 1;
                }
                if start == pos {
                    return None;
                }
                let name = &s[start..pos];
                if !super::super::scope::is_valid_identifier(name) {
                    return None;
                }
                if s[pos..].starts_with('(') {
                    let close = find_matching_close(s, pos, '(', ')')?;
                    let inner = &s[pos + 1..close];
                    let args = if inner.trim().is_empty() {
                        Vec::new()
                    } else {
                        split_top_level(inner, ',')?
                    };
                    toks.push(SuffixTok::Call(name.to_string(), args));
                    pos = close + 1;
                } else {
                    toks.push(SuffixTok::Seg(name.to_string()));
                }
            } else if s[pos..].starts_with('[') {
                let close = find_matching_close(s, pos, '[', ']')?;
                let expr = s[pos + 1..close].trim();
                if expr.is_empty() {
                    return None;
                }
                toks.push(SuffixTok::Index(expr.to_string()));
                pos = close + 1;
            } else {
                return None;
            }
        }
        Some(toks)
    }
}

fn is_single_primary(inner: &str) -> bool {
    let s = inner.trim();
    if s.starts_with('(') {
        return find_matching_close(s, 0, '(', ')').is_some_and(|c| c == s.len() - 1);
    }
    if let Some((_, _, rest)) = parse_call_head(s) {
        return rest.trim().is_empty();
    }
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '.' | ':' | '[' | ']'))
}
