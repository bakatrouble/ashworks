//! `MediaList.toEscapedString` rendering (Batik media queries).

/// `MediaList.toEscapedString` (`flash/css/MediaList.java:52-57`):
/// comma-joined Batik-rendered queries with `"` escaped for
/// ActionScript source. Segments arrive `and`-split (the port
/// parser); rejoining restores the prelude before query splitting.
#[must_use]
pub fn escape_media_list(queries: &[String]) -> String {
    render_media_list(queries).replace('"', "\\\"")
}

/// The same Batik-rendered media query text without the AS-source
/// escaping: the genco emitters quote it with
/// `genco::tokens::quoted`, which owns the escaping (FLEX-284).
#[must_use]
pub fn render_media_list(queries: &[String]) -> String {
    let joined = queries.join(" and ");
    split_top_level_commas(&joined)
        .iter()
        .map(|query| render_media_query(query))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Split on top-level commas (paren/quote aware).
fn split_top_level_commas(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0usize;
    for (index, char) in text.char_indices() {
        match quote {
            Some(open) if char == open => quote = None,
            Some(_) => {}
            None => match char {
                '"' | '\'' => quote = Some(char),
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    parts.push(text[start..index].to_string());
                    start = index + 1;
                }
                _ => {}
            },
        }
    }
    parts.push(text[start..].to_string());
    parts
}

enum MediaToken {
    Word(String),
    Paren(String),
}

/// Tokenize one query into words and balanced paren groups.
fn media_tokens(text: &str) -> Vec<MediaToken> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0usize;
    while index < chars.len() {
        let char = chars[index];
        if char.is_whitespace() {
            index += 1;
        } else if char == '(' {
            let start = index;
            let mut depth = 0usize;
            let mut quote: Option<char> = None;
            while index < chars.len() {
                let c = chars[index];
                match quote {
                    Some(open) if c == open => quote = None,
                    Some(_) => {}
                    None => match c {
                        '"' | '\'' => quote = Some(c),
                        '(' => depth += 1,
                        ')' => {
                            depth -= 1;
                            if depth == 0 {
                                index += 1;
                                break;
                            }
                        }
                        _ => {}
                    },
                }
                index += 1;
            }
            let inner: String = chars[start + 1..index.saturating_sub(1)].iter().collect();
            tokens.push(MediaToken::Paren(inner));
        } else {
            let start = index;
            while index < chars.len() && !chars[index].is_whitespace() && chars[index] != '(' {
                index += 1;
            }
            tokens.push(MediaToken::Word(chars[start..index].iter().collect()));
        }
    }
    tokens
}

/// Render one query the Batik way (`Parser.parseMediaQuery`
/// :591-657, `CSSSACMediaQuery.toString`): `only` dropped, `not`
/// kept, expressions `and`-joined. Unrecognized shapes pass through
/// trimmed verbatim.
fn render_media_query(query: &str) -> String {
    let raw = query.trim();
    let tokens = media_tokens(raw);
    let mut index = 0usize;
    let mut not = false;
    let mut media_type: Option<String> = None;
    if let Some(MediaToken::Word(word)) = tokens.first() {
        let lower = word.to_ascii_lowercase();
        if lower == "not" || lower == "only" {
            not = lower == "not";
            index = 1;
            match tokens.get(index) {
                Some(MediaToken::Word(word)) => {
                    media_type = Some(word.clone());
                    index += 1;
                }
                _ => return raw.to_string(),
            }
        } else {
            media_type = Some(word.clone());
            index = 1;
        }
    }
    let mut expressions: Vec<String> = Vec::new();
    while index < tokens.len() {
        if !expressions.is_empty() || media_type.is_some() {
            match &tokens[index] {
                MediaToken::Word(word) if word.eq_ignore_ascii_case("and") => index += 1,
                _ => return raw.to_string(),
            }
        }
        match tokens.get(index) {
            Some(MediaToken::Paren(inner)) => {
                expressions.push(render_media_expression(inner));
                index += 1;
            }
            _ => return raw.to_string(),
        }
    }
    if media_type.is_none() && expressions.is_empty() {
        return raw.to_string();
    }
    let mut out = String::new();
    if let Some(kind) = &media_type {
        if not {
            out.push_str("not ");
        }
        out.push_str(kind);
    }
    for expression in &expressions {
        if !out.is_empty() {
            out.push_str(" and ");
        }
        out.push_str(expression);
    }
    out
}

/// `(feature:value)` (`CSSSACMediaExpression.appendToStringBuffer`).
fn render_media_expression(inner: &str) -> String {
    let trimmed = inner.trim();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    for (index, char) in trimmed.char_indices() {
        match quote {
            Some(open) if char == open => quote = None,
            Some(_) => {}
            None => match char {
                '"' | '\'' => quote = Some(char),
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                ':' if depth == 0 => {
                    let feature = trimmed[..index].trim();
                    let value = render_lexical_chain(trimmed[index + 1..].trim());
                    return format!("({feature}:{value})");
                }
                _ => {}
            },
        }
    }
    format!("({trimmed})")
}

/// Lexical-unit chain rendering (`CSSLexicalUnit`): units join with
/// single spaces (`appendNextToStringBuffer`), comma units render
/// as ` , ` separators.
fn render_lexical_chain(text: &str) -> String {
    split_top_level_commas(text)
        .iter()
        .map(|part| {
            lexical_chunks(part)
                .iter()
                .map(|chunk| render_lexical_token(chunk))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join(" , ")
}

/// Whitespace-separated chunks respecting quotes and paren groups.
fn lexical_chunks(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut chunks = Vec::new();
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index].is_whitespace() {
            index += 1;
            continue;
        }
        let start = index;
        let mut depth = 0usize;
        let mut quote: Option<char> = None;
        while index < chars.len() {
            let c = chars[index];
            match quote {
                Some(open) if c == open => {
                    quote = None;
                    index += 1;
                    if depth == 0 {
                        break;
                    }
                }
                Some(_) => index += 1,
                None => match c {
                    '"' | '\'' => {
                        quote = Some(c);
                        index += 1;
                    }
                    '(' => {
                        depth += 1;
                        index += 1;
                    }
                    ')' => {
                        depth = depth.saturating_sub(1);
                        index += 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    c if c.is_whitespace() && depth == 0 => break,
                    _ => index += 1,
                },
            }
        }
        chunks.push(chars[start..index].iter().collect());
    }
    chunks
}

/// One lexical unit (`CSSLexicalUnit` subclasses): strings are
/// double-quoted with `"` folded to `'`; dimensions render the
/// float value (`Float.toString`) plus unit; integers canonically.
fn render_lexical_token(token: &str) -> String {
    let bytes = token.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        let inner = &token[1..token.len() - 1];
        return format!("\"{}\"", inner.replace('"', "'"));
    }
    if let Some((name, inner)) = token.split_once('(')
        && token.ends_with(')')
    {
        return format!("{}({})", name, render_lexical_chain(inner));
    }
    // Numeric prefix (dimension or plain number) + optional unit.
    let numeric_len = token
        .char_indices()
        .take_while(|(_, c)| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E'))
        .last()
        .map_or(0, |(index, c)| index + c.len_utf8());
    if numeric_len > 0 && token[..numeric_len].chars().any(|c| c.is_ascii_digit()) {
        let (number, unit) = token.split_at(numeric_len);
        if let Ok(value) = number.parse::<i32>()
            && unit.is_empty()
        {
            return value.to_string();
        }
        if let Ok(value) = number.parse::<f32>() {
            let mut rendered = format!("{value}");
            if !rendered.contains(['.', 'e', 'E']) {
                rendered.push_str(".0");
            }
            return format!("{rendered}{unit}");
        }
    }
    token.to_string()
}

// ---------------------------------------------------------------------------
// IR
// ---------------------------------------------------------------------------
