//! Doc-comment scanning and association.
//!
//! The `asc-frontend` lexer skips comments (`lexer/mod.rs`: "`//` +
//! `/* */` comments (skipped)"), so doc comments never reach the AST.
//! The reference keeps them as `DOCCOMMENT_TOKEN`s and attaches them to
//! the following annotatable directive like metadata
//! (`Parser.java:640-660` `getNextToken`, `:3555-3563` `parseMetaData`).
//!
//! This module reproduces that attachment over source text: scan for
//! `/** … */` comments (the `/**/` empty block comment is not a doc
//! comment — `Scanner.java:1393-1410` `blockcommentstart_state`), then
//! attach a comment to a declaration when only whitespace, non-doc
//! comments, `[...]` metadata, and attribute identifiers intervene
//! between the comment end and the declaration keyword offset (the
//! parser's span offset for `class`/`function`/`var`/…).

use crate::asdoc::model::{DocComment, DocTag};

/// One scanned doc comment: byte range of the whole `/** … */` text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawComment {
    pub start: usize,
    pub end: usize,
    /// Comment text including the `/**` and `*/` delimiters.
    pub text: String,
}

/// Scan `src` for doc comments, skipping string literals, line and
/// block comments (a `/**` inside any of those is not a doc comment —
/// the reference scanner is stateful the same way). Regex literals are
/// not tracked (a `/…/` containing `/*` would false-positive; the
/// reference lookback rule is approximated by the division case only).
#[must_use]
pub fn scan_doc_comments(src: &str) -> Vec<RawComment> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' | b'\'' => {
                i = skip_string(bytes, i);
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                i = skip_line_comment(bytes, i);
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let is_doc = bytes.get(i + 2) == Some(&b'*') && bytes.get(i + 3) != Some(&b'/');
                let end = block_comment_end(bytes, i);
                if is_doc {
                    out.push(RawComment {
                        start: i,
                        end,
                        text: src[i..end].to_string(),
                    });
                }
                i = end;
            }
            _ => i += 1,
        }
    }
    out
}

fn skip_string(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            c if c == quote => return i + 1,
            b'\n' => return i,
            _ => i += 1,
        }
    }
    bytes.len()
}

fn skip_line_comment(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 2;
    while i < bytes.len() && bytes[i] != b'\n' {
        i += 1;
    }
    i
}

/// End offset (exclusive) of the block comment starting at `start`;
/// unterminated comments run to end of input.
fn block_comment_end(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 2;
    while i + 1 < bytes.len() {
        if bytes[i] == b'*' && bytes[i + 1] == b'/' {
            return i + 2;
        }
        i += 1;
    }
    bytes.len()
}

/// Parse one raw `/** … */` comment into description + `@tag`s.
///
/// Line cleaning strips the leading `*` alignment; a tag starts at an
/// `@` preceded by whitespace (or start) and followed by a letter, so
/// `@return` mid-line works (reference probe: `Gets label. @return x`)
/// while `user@example` does not. Tag values run to the next tag.
#[must_use]
pub fn parse_doc_comment(raw: &str) -> DocComment {
    let inner = raw
        .strip_prefix("/**")
        .and_then(|rest| rest.strip_suffix("*/"))
        .unwrap_or(raw);
    let inner = inner.strip_prefix('*').unwrap_or(inner);
    let cleaned: Vec<String> = inner
        .lines()
        .map(|line| {
            let line = line.trim_end();
            let line = line.trim_start();
            let line = line.strip_prefix('*').unwrap_or(line);
            line.strip_prefix(' ').unwrap_or(line).to_string()
        })
        .collect();
    let text = cleaned.join("\n");
    split_tags(&text)
}

fn split_tags(text: &str) -> DocComment {
    let bytes = text.as_bytes();
    let mut starts: Vec<(usize, usize)> = Vec::new(); // (at, name_end)
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@'
            && (i == 0 || bytes[i - 1].is_ascii_whitespace())
            && bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic)
        {
            let mut end = i + 1;
            while end < bytes.len()
                && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_' || bytes[end] == b'-')
            {
                end += 1;
            }
            starts.push((i, end));
            i = end;
        } else {
            i += 1;
        }
    }
    let desc_end = starts.first().map_or(text.len(), |(at, _)| *at);
    let description = text[..desc_end].trim().to_string();
    let mut tags = Vec::new();
    for (idx, (at, name_end)) in starts.iter().enumerate() {
        let value_end = starts.get(idx + 1).map_or(text.len(), |(next, _)| *next);
        tags.push(DocTag {
            name: text[*at + 1..*name_end].to_string(),
            value: text[*name_end..value_end].trim().to_string(),
        });
    }
    DocComment { description, tags }
}

/// The doc comment attached to a declaration whose keyword starts at
/// `keyword_offset`: the nearest preceding doc comment whose
/// intervening text is only whitespace, non-doc comments, `[...]`
/// metadata, and attribute identifiers (`public static …`).
#[must_use]
pub fn doc_for_offset(
    src: &str,
    comments: &[RawComment],
    keyword_offset: usize,
) -> Option<DocComment> {
    let candidate = comments
        .iter()
        .filter(|c| c.end <= keyword_offset)
        .max_by_key(|c| c.end)?;
    intervening_ok(&src[candidate.end..keyword_offset]).then(|| parse_doc_comment(&candidate.text))
}

/// True when `text` contains only whitespace, `//`/`/* */` comments,
/// balanced `[...]` groups (strings inside respected), and identifier
/// tokens with `::` qualifiers. Anything else (braces, semicolons,
/// string literals at top level, …) breaks attachment.
fn intervening_ok(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b if b.is_ascii_whitespace() => i += 1,
            b'/' if bytes.get(i + 1) == Some(&b'/') => i = skip_line_comment(bytes, i),
            b'/' if bytes.get(i + 1) == Some(&b'*') => i = block_comment_end(bytes, i),
            b'[' => match skip_bracket(bytes, i) {
                Some(next) => i = next,
                None => return false,
            },
            b if b.is_ascii_alphabetic() || b == b'_' || b == b'$' => {
                i = skip_ident(bytes, i);
                // Qualified attribute (`ns::name`): consume `::ident` runs.
                while bytes.get(i) == Some(&b':') && bytes.get(i + 1) == Some(&b':') {
                    i += 2;
                    if bytes.get(i) == Some(&b'*') {
                        i += 1;
                    } else {
                        i = skip_ident(bytes, i);
                    }
                }
            }
            _ => return false,
        }
    }
    true
}

fn skip_ident(bytes: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$')
    {
        i += 1;
    }
    i
}

/// Skip a balanced `[...]` group starting at `start` (quote-aware).
fn skip_bracket(bytes: &[u8], start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'"' | b'\'' => i = skip_string(bytes, i),
            b'[' => {
                depth += 1;
                i += 1;
            }
            b']' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => i += 1,
        }
    }
    None
}
