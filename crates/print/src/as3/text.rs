//! Canonical text spellings: string quoting, metadata values,
//! and token-merge hazards between adjacent printed pieces.

/// A string literal in the one canonical spelling: double quotes,
/// escaping only `"`, `\`, the named controls (`\b \f \v \n \r \t`),
/// and any other control or line-separator char as `\uXXXX`
/// (lowercase hex). Every escape decodes back through the parser's
/// string decoder to the original value.
#[must_use]
pub fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\u{b}' => out.push_str("\\v"),
            c if (c as u32) < 0x20
                || (c as u32) == 0x7f
                || (c as u32) == 0x2028
                || (c as u32) == 0x2029 =>
            {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Canonical metadata argument value for the collapsed string the
/// parser stored: booleans/null, numbers, and regexps keep their
/// bare spelling (they re-derive the same value string); every
/// other value — original strings and identifiers alike, which
/// the AST does not distinguish — is a quoted string.
#[must_use]
pub fn meta_value(value: &str) -> String {
    if matches!(value, "true" | "false" | "null") {
        return value.to_string();
    }
    if let Some(rest) = value.strip_prefix('+')
        && is_number_text(rest)
    {
        return rest.to_string();
    }
    if is_number_text(value) || is_regex_text(value) {
        return value.to_string();
    }
    quoted(value)
}

fn is_number_text(text: &str) -> bool {
    let body = text.strip_prefix('-').unwrap_or(text);
    if body.is_empty() {
        return false;
    }
    if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        return !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    let mut chars = body.chars().peekable();
    let mut digits = take_digits(&mut chars);
    if chars.peek() == Some(&'.') {
        chars.next();
        digits += take_digits(&mut chars);
    }
    if digits == 0 {
        return false;
    }
    match chars.next() {
        None => true,
        Some('e' | 'E') => {
            if matches!(chars.peek(), Some('+' | '-')) {
                chars.next();
            }
            take_digits(&mut chars) > 0 && chars.next().is_none()
        }
        Some(_) => false,
    }
}

fn take_digits(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> usize {
    let mut count = 0usize;
    while matches!(chars.peek(), Some(c) if c.is_ascii_digit()) {
        chars.next();
        count += 1;
    }
    count
}

fn is_regex_text(value: &str) -> bool {
    let Some(rest) = value.strip_prefix('/') else {
        return false;
    };
    let Some(close) = rest.rfind('/') else {
        return false;
    };
    let (pattern, flags) = rest.split_at(close);
    !pattern.is_empty()
        && !pattern.contains(['/', '\n', '\r'])
        && flags[1..]
            .chars()
            .all(|c| matches!(c, 'g' | 'i' | 'm' | 's' | 'x'))
}

/// Would emitting `prev` immediately before `next` merge the two
/// into different token(s) (`a--b`, `a//b`, `a<<b`, …)?
#[must_use]
pub fn merges(prev: Option<char>, next: Option<char>) -> bool {
    let (Some(a), Some(b)) = (prev, next) else {
        return false;
    };
    if is_word_char(a) && is_word_char(b) {
        return true;
    }
    match a {
        '+' => b == '+',
        '-' => b == '-',
        '/' => b == '/' || b == '*',
        '<' => b == '<',
        '>' => b == '>',
        '&' => b == '&',
        '|' => b == '|',
        '=' => b == '=',
        _ => false,
    }
}

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'
}

/// A line comment in canonical spacing: `//` gains one space when
/// the next char is not whitespace, a third `/`, or end of text
/// (doc comments and bare `//` stay verbatim).
#[must_use]
pub fn line_comment(text: &str, insert_space: bool) -> String {
    if !insert_space {
        return text.to_string();
    }
    let Some(rest) = text.strip_prefix("//") else {
        return text.to_string();
    };
    match rest.chars().next() {
        None | Some('/') => text.to_string(),
        Some(c) if c.is_whitespace() => text.to_string(),
        Some(_) => format!("// {rest}"),
    }
}
