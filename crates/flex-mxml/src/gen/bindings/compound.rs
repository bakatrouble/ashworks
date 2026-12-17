//! Compound binding sources (`DataBindingFirstPassEvaluator`):
//! every binary operator except `as` resets the watcher list
//! between operands (`BinaryExpressionNode` `:279-302`), a
//! conditional resets between condition and branches
//! (`ConditionalExpressionNode` `:395-428`), unary expressions
//! walk their operand, parenthesized expressions are transparent
//! (`ListNode`), and `this.` contributes no watcher (the selector
//! is the root). Each operand therefore walks with fresh roots,
//! exactly like the additive sources the walk already split.

use super::super::Codegen;
use super::watchers::split_plain_path;

/// Whether `source` is a prefix/postfix `++`/`--` on a single
/// bare identifier: Java creates no watcher for the operand
/// (reference-probed: `++count`/`count++` consume no id).
pub(super) fn is_increment_operand(source: &str) -> bool {
    let s = source.trim();
    let bare = |t: &str| {
        !t.is_empty()
            && t.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
            && super::super::scope::is_valid_identifier(t)
    };
    if let Some(rest) = s.strip_prefix("++").or_else(|| s.strip_prefix("--")) {
        return bare(rest.trim());
    }
    if let Some(rest) = s.strip_suffix("++").or_else(|| s.strip_suffix("--")) {
        return bare(rest.trim());
    }
    false
}
/// Whole-source normalization shared by the legacy walk and the
/// id simulation: unwrap redundant parentheses and drop leading
/// unary operators (`-`, `!`, `+`, `~`, `typeof `, `void `,
/// `delete `). A leading `this.` is deliberately kept: the
/// downstream walks drop it where Java creates no watcher, and
/// the `getRef` fallback through a `this`-rooted indexed member
/// resolves later segments on the pre-index type
/// (`DataBindingFirstPassEvaluator.java:1054-1099`).
pub(super) fn normalize_source(source: &str) -> String {
    let mut s = source.trim().to_string();
    loop {
        let cur = s.trim().to_string();
        if cur.len() >= 2
            && cur.starts_with('(')
            && super::xml_path::find_matching_close(&cur, 0, '(', ')') == Some(cur.len() - 1)
        {
            s = cur[1..cur.len() - 1].to_string();
            continue;
        }
        let mut stripped = false;
        for op in ["typeof ", "void ", "delete "] {
            if let Some(rest) = cur.strip_prefix(op)
                && starts_operand(rest.trim())
            {
                s = rest.to_string();
                stripped = true;
                break;
            }
        }
        if stripped {
            continue;
        }
        if let Some(first) = cur.chars().next()
            && matches!(first, '!' | '~' | '+' | '-')
            && starts_operand(cur[first.len_utf8()..].trim())
        {
            s = cur[first.len_utf8()..].to_string();
            continue;
        }
        return cur;
    }
}

fn starts_operand(s: &str) -> bool {
    matches!(s.chars().next(), Some(c) if c.is_ascii_alphabetic() || matches!(c, '_' | '$' | '(' | '@'))
}

/// Split a compound source into operands at top-level binary
/// operators and ternary separators (string/depth aware, `::`
/// qualified names never split). The `as` operator never splits:
/// it does not reset (`:286`), and cast shapes dispatch earlier.
pub(super) fn split_compound_sides(source: &str) -> Option<Vec<String>> {
    const OPS: &[&str] = &[
        "===", "!==", ">>>", "<<", ">>", "==", "!=", "<=", ">=", "&&", "||", "<", ">", "+", "-",
        "*", "/", "%", "&", "|", "^",
    ];
    const WORD_OPS: &[&str] = &["instanceof", "in"];
    let chars: Vec<(usize, char)> = source.char_indices().collect();
    let mut sides = Vec::new();
    let mut depth = 0i32;
    let mut in_str: Option<char> = None;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < chars.len() {
        let (bp, c) = chars[i];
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
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ if depth == 0 => {
                let ternary = (c == '?')
                    || (c == ':'
                        && !source[..bp].ends_with(':')
                        && !source[bp + 1..].starts_with(':'));
                if ternary && !source[start..bp].trim().is_empty() {
                    sides.push(source[start..bp].trim().to_string());
                    start = bp + 1;
                    i += 1;
                    continue;
                }
                let rest = &source[bp..];
                let prev_ok = source[..bp]
                    .chars()
                    .next_back()
                    .is_none_or(|p| !(p.is_ascii_alphanumeric() || matches!(p, '_' | '$' | '.')));
                if prev_ok
                    && let Some(op) =
                        WORD_OPS
                            .iter()
                            .find(|op| rest.starts_with(**op))
                            .filter(|op| {
                                rest[op.len()..].chars().next().is_none_or(|n| {
                                    !(n.is_ascii_alphanumeric() || n == '_' || n == '$')
                                })
                            })
                    && !source[start..bp].trim().is_empty()
                {
                    sides.push(source[start..bp].trim().to_string());
                    start = bp + op.len();
                    i += op.len();
                    continue;
                }
                if let Some(op) = OPS.iter().find(|op| rest.starts_with(**op)).filter(|op| {
                    // `++`/`--` are increment tokens, not two
                    // binary operators (either side).
                    let prev = source[..bp].chars().next_back();
                    !((**op == "+" && rest[1..].starts_with('+'))
                        || (**op == "-" && rest[1..].starts_with('-'))
                        || (**op == "+" && prev == Some('+'))
                        || (**op == "-" && prev == Some('-')))
                }) && !source[start..bp].trim().is_empty()
                {
                    sides.push(source[start..bp].trim().to_string());
                    start = bp + op.len();
                    i += op.len();
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    if in_str.is_some() || depth != 0 {
        return None;
    }
    let last = source[start..].trim();
    if last.is_empty() {
        return None;
    }
    sides.push(last.to_string());
    Some(sides)
}

impl Codegen<'_> {
    /// A compound operand naming only a class (`count instanceof
    /// Number`, `x in helpers.Thing`): the identifier resolves to
    /// a class definition, not a document member, so
    /// `watchIdentifier` creates no watcher for it
    /// (`:1298-1353`).
    pub(super) fn is_class_operand(&self, part: &str) -> bool {
        let owned = normalize_source(part);
        let Some((segs, index)) = split_plain_path(&owned) else {
            return false;
        };
        if index.is_some()
            || segs.is_empty()
            || self.members.contains_key(&segs[0])
            || self.script_var_decl(&segs[0]).is_some()
            || self.root_seg_info(&segs[0]).is_some()
        {
            return false;
        }
        self.cast_type_for(&owned).is_some()
    }
}

/// Split on `sep` at paren/bracket depth 0, outside strings.
pub(super) fn split_top_level(source: &str, sep: char) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut cur = String::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        if in_str {
            cur.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                cur.push(c);
            }
            '(' | '[' => {
                depth += 1;
                cur.push(c);
            }
            ')' | ']' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
                cur.push(c);
            }
            c if c == sep && depth == 0 => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    if in_str || depth != 0 {
        return None;
    }
    parts.push(cur);
    Some(parts)
}

/// Parse a bare-identifier call `name(args…)`: the callee path and
/// its top-level comma-split arguments (empty for `name()`). The
/// callee must be one plain identifier: a composed source such as
/// `"Go " + (who)` starts with a parenthesized span but is an
/// additive expression, not a call, and must not consume a
/// `FunctionReturnWatcher` id (`DataBindingFirstPassEvaluator`
/// walks the parsed AST, where the top node distinguishes the two).
pub(super) fn parse_call(source: &str) -> Option<(String, Vec<String>)> {
    parse_call_full(source)
        .filter(|(path, _)| !path.contains('.') && super::super::scope::is_valid_identifier(path))
}

/// Parse any dotted-path call `path(args…)`: callee path string
/// (segments and trailing `[index]`s as written) and arguments.
pub(super) fn parse_call_full(source: &str) -> Option<(String, Vec<String>)> {
    let open = source.find('(')?;
    let path = source[..open].trim();
    if path.is_empty() {
        return None;
    }
    let inner = source[open + 1..].strip_suffix(')')?;
    let args = if inner.trim().is_empty() {
        Vec::new()
    } else {
        split_top_level(inner, ',')?
    };
    Some((path.to_string(), args))
}
