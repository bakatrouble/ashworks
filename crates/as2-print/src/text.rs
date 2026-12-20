//! Canonical text spellings: string quoting for the AS2 string
//! decoder, and token-merge hazards between adjacent pieces.

/// A string literal in the one canonical spelling: double quotes,
/// escaping only `"`, `\`, and the named controls the AS2 decoder
/// actually decodes (`\n \r \t`). Every other character — other
/// controls included — is emitted raw: sequences like `\b` or
/// `\uXXXX` would reparse to different characters because the AS2
/// decoder keeps an unrecognized escape's backslash (so a literal
/// backslash followed by `b` must print as `\\b`, never `\b`).
/// Every emitted form decodes back through the parser's decoder
/// to the original value.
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
            c => out.push(c),
        }
    }
    out.push('"');
    out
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
