//! The `StringUtils` token scanners (`StringUtils.java:151-271`,
//! `198-216`, `498-585`) and the string arms of `TextParser`
//! (`TextParser.java:514-606,724-815,820-860,931-976,1050-1145`).
use super::TextFlags;

/// `StringUtils.findNthUnescaped` (`StringUtils.java:151-168`):
/// byte index of the `n`th `needle` not preceded by a backslash.
pub(crate) fn find_nth_unescaped(needle: u8, n: usize, s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut count = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && bytes[i - 1] == b'\\' {
            continue;
        }
        if b == needle {
            count += 1;
            if count == n {
                return Some(i);
            }
        }
    }
    None
}

/// `StringUtils.findClosingToken` (`StringUtils.java:250-271`):
/// matching close token for the open token at `start`, counting
/// nested pairs and skipping backslash-escaped chars.
pub(crate) fn find_closing_token(open: u8, close: u8, s: &str, start: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut idx = start + 1;
    let mut depth: i64 = 0;
    while idx < bytes.len() {
        let c = bytes[idx];
        if idx > 0 && bytes[idx - 1] == b'\\' {
            idx += 1;
            continue;
        }
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
        }
        if depth < 0 {
            break;
        }
        idx += 1;
    }
    (idx < bytes.len()).then_some(idx)
}

/// `TextParser.isBindingExpression` (`TextParser.java:931-946`): an
/// unescaped `{` with its matching unescaped `}`.
#[must_use]
pub fn is_binding_expression(s: &str) -> bool {
    let Some(open) = find_nth_unescaped(b'{', 1, s) else {
        return false;
    };
    find_closing_token(b'{', b'}', s, open).is_some()
}

/// `TextParser.isTwoWayBindingExpression` (`TextParser.java:955-976`).
#[must_use]
pub fn is_two_way_binding_expression(s: &str) -> bool {
    let Some(open) = find_nth_unescaped(b'{', 1, s) else {
        return false;
    };
    if open == 0 {
        return false;
    }
    if find_nth_unescaped(b'@', 1, s) != Some(open - 1) {
        return false;
    }
    find_closing_token(b'{', b'}', s, open).is_some()
}

/// `StringUtils.cleanupEscapedChar` (`StringUtils.java:198-216`):
/// drop every backslash that immediately precedes `escaped`.
pub(crate) fn cleanup_escaped_char(escaped: char, s: &str) -> String {
    if !s.contains(escaped) || !s.contains('\\') {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for i in 0..chars.len().saturating_sub(1) {
        if chars[i] != '\\' || chars[i + 1] != escaped {
            out.push(chars[i]);
        }
    }
    if let Some(&last) = chars.last() {
        out.push(last);
    }
    out
}

/// `TextParser.cleanupBindingEscapes` (`TextParser.java:892-897`).
pub(crate) fn cleanup_binding_escapes(s: &str) -> String {
    let s = cleanup_escaped_char('{', s);
    cleanup_escaped_char('}', &s)
}

/// `TextParser.cleanupAtFunctionEscapes` (`TextParser.java:905-909`).
pub(crate) fn cleanup_at_function_escapes(s: &str) -> String {
    cleanup_escaped_char('@', s)
}

/// `StringUtils.collapseWhitespace` (`StringUtils.java:560-585`)
/// with replacement `' '`.
pub(crate) fn collapse_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_was_space = true;
    for c in s.chars() {
        if c.is_whitespace() {
            if !last_was_space {
                out.push(' ');
            }
            last_was_space = true;
        } else {
            out.push(c);
            last_was_space = false;
        }
    }
    out.trim().to_string()
}

/// `StringUtils.unformatString` (`StringUtils.java:498-549`):
/// `\uXXXX` decodes; any other `\x` pair keeps both chars.
pub(crate) fn unformat_string(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        if c == '\\' && i < chars.len() {
            let next = chars[i];
            i += 1;
            if next == 'u' && i + 3 < chars.len() {
                // `i + 3 < len` mirrors the Java bound exactly.
                let digits = &chars[i..i + 4];
                let parsed = u32::from_str_radix(&digits.iter().collect::<String>(), 16);
                if let Ok(value) = parsed {
                    if let Some(ch) = char::from_u32(value) {
                        out.push(ch);
                    }
                    i += 4;
                } else {
                    // Malformed \uxxxx: Java throws; the value came
                    // from MXML text the builder accepted, so keep
                    // the raw pair instead of failing.
                    out.push('\\');
                    out.push('u');
                }
            } else if next == 'u' {
                out.push('u');
            } else {
                out.push('\\');
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// `TextParser.isArray` (`TextParser.java:1050-1063`); `text` must
/// already be trimmed (the Java `assert`).
pub(crate) fn is_array_text(text: &str) -> bool {
    text.len() >= 2 && text.starts_with('[') && text.ends_with(']')
}

/// `TextParser.isEmptyArray` (`TextParser.java:1065-1076`).
pub(crate) fn is_empty_array_text(text: &str) -> bool {
    is_array_text(text) && control_trim(&text[1..text.len() - 1]).is_empty()
}

/// `TextParser.parseBoolean` (`TextParser.java:820-825`): note the
/// asymmetry — the collapsed text decides `true`, the raw text must
/// equal `false` ignoring case.
pub(crate) fn parse_boolean(text: &str) -> Option<bool> {
    let collapsed = collapse_whitespace(text);
    let value = collapsed.eq_ignore_ascii_case("true");
    if value || text.eq_ignore_ascii_case("false") {
        Some(value)
    } else {
        None
    }
}

/// `TextParser.parseString` (`TextParser.java:724-740`).
pub(crate) fn parse_string(text: &str, flags: TextFlags) -> String {
    let mut text = text.to_string();
    if flags.collapse_white_space {
        text = collapse_whitespace(&text);
    }
    if !flags.ignore_at_function_escape
        && text.len() > 1
        && text.starts_with('\\')
        && matches!(text.as_bytes().get(1), Some(b'\\' | b'@'))
    {
        text.remove(0);
    }
    text
}

/// `TextParser.parseRegExp` (`TextParser.java:830-834`) over
/// `/.*/[gimsx]*` (`TextParser.java:56`): `.` excludes line
/// terminators and the closing slash is the last `/` whose tail is
/// all flag chars.
pub(crate) fn parse_reg_exp(text: &str) -> Option<String> {
    let body = text.strip_prefix('/')?;
    let last_slash = body.rfind('/')?;
    let flags = &body[last_slash + 1..];
    if !flags
        .chars()
        .all(|c| matches!(c, 'g' | 'i' | 'm' | 's' | 'x'))
    {
        return None;
    }
    let pattern = &body[..last_slash];
    if pattern
        .chars()
        .any(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
    {
        return None;
    }
    Some(text.to_string())
}

/// `StandardDefs.isReservedWord` (`StandardDefs.java:627-687`).
fn is_reserved_word(s: &str) -> bool {
    const RESERVED: &[&str] = &[
        "as",
        "break",
        "case",
        "catch",
        "class",
        "continue",
        "default",
        "do",
        "else",
        "extends",
        "false",
        "final",
        "finally",
        "for",
        "function",
        "goto",
        "if",
        "implements",
        "import",
        "in",
        "include",
        "instanceof",
        "interface",
        "is",
        "namespace",
        "new",
        "null",
        "package",
        "private",
        "protected",
        "public",
        "return",
        "static",
        "super",
        "switch",
        "synchronized",
        "this",
        "throw",
        "transient",
        "true",
        "try",
        "typeof",
        "use",
        "var",
        "void",
        "volatile",
        "while",
        "with",
    ];
    RESERVED.contains(&s)
}

/// `TextParser.parseClassName` (`TextParser.java:856-860`) over
/// `isQualifiedName` (`TextParser.java:1166-1169`): dotted
/// identifiers, whole text not a reserved word.
pub(crate) fn parse_class_name(text: &str) -> Option<String> {
    let name = control_trim(text);
    let qualified = !name.is_empty()
        && name.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
    if qualified && !is_reserved_word(name) {
        Some(name.to_string())
    } else {
        None
    }
}

/// `TextParser.parseStringList` (`TextParser.java:746-815`):
/// quote/bracket-aware comma split over `[text]` when the text is
/// not already bracketed; empty elements survive (only the
/// bracketed-empty shape returns no elements).
#[must_use]
pub fn parse_string_list(text: Option<&str>) -> Vec<String> {
    let wrapped;
    let work: &str = match text {
        Some(t) => {
            let trimmed = control_trim(t);
            if !is_array_text(trimmed) {
                wrapped = format!("[{t}]");
                &wrapped
            } else if is_empty_array_text(trimmed) {
                return Vec::new();
            } else {
                t
            }
        }
        None => "",
    };
    let mut result: Vec<String> = Vec::new();
    let mut buffer = String::new();
    let mut quote_char = '\'';
    let mut in_quotes = false;
    for c in work.chars().skip(1) {
        match c {
            '[' => {
                if in_quotes {
                    buffer.push(c);
                }
            }
            '"' | '\'' => {
                if in_quotes {
                    if quote_char == c {
                        in_quotes = false;
                    } else {
                        buffer.push(c);
                    }
                } else {
                    in_quotes = true;
                    quote_char = c;
                }
            }
            ',' | ']' => {
                if in_quotes {
                    buffer.push(c);
                } else {
                    result.push(control_trim(&buffer).to_string());
                    buffer.clear();
                }
            }
            _ => buffer.push(c),
        }
    }
    result
}

/// `TextParser.analyzeScopedName` (`TextParser.java:1141-1145`):
/// Java `String.split("\\.")` (trailing empty segments discarded)
/// must yield exactly two parts — empty interior/leading segments
/// survive (`".state"` → `["", "state"]`, `"a.b."` → `["a", "b"]`).
pub(crate) fn analyze_scoped_name(name: &str) -> Option<(&str, &str)> {
    if !name.contains('.') {
        return None;
    }
    let mut parts: Vec<&str> = name.split('.').collect();
    while parts.last() == Some(&"") {
        parts.pop();
    }
    match parts.as_slice() {
        [base, state] => Some((*base, *state)),
        _ => None,
    }
}

/// Strip leading/trailing chars `<= ' '` (the mxml text-parser
/// trim rule `TextParser.java:488,516,858`): authored values may
/// carry control whitespace that Unicode `trim` would not strip
/// (and vice versa), so the rule is part of the input grammar.
pub(crate) fn control_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}
