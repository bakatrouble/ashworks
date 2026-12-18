//! Doc-comment scanning, `doctext` construction, and attachment
//! for `asc -doc` (`Scanner.java:1393-1570` doccomment states,
//! `Parser.java:3555-3561` `parseMetaData`).
//!
//! The reference scanner pre-renders each `/** … */` comment into
//! a doctext string (`<description><![CDATA[…]]>` plus one
//! `<tag><![CDATA[…]]></tag>` segment per `@tag`, built by
//! `getDocTextBuffer`, `Scanner.java:386-391,406-407`) and the
//! doc emitter appends that string verbatim
//! (`DocCommentNode.java:427-450`). The state machine below
//! reproduces it exactly, including its quirks: a `*` in the text
//! consumes the following character (`doccommentstar_state`
//! default branch drops it), `@tag` names end at whitespace with
//! extra blanks skipped, and line breaks normalize to `\n`.
//!
//! Attachment mirrors the parser: a comment binds to the next
//! annotatable definition when only whitespace, comments,
//! `[...]` metadata, and attribute identifiers intervene (the
//! same rule `asdoc-cli/src/comment.rs` uses over source text).

use std::fmt::Write as _;

/// One scanned doc comment: byte range and raw text.
#[derive(Clone, Debug)]
pub struct RawComment {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// Scan `src` for doc comments, skipping string literals and
/// non-doc comments (a `/**` inside either is not a doc comment;
/// `/**/` is an empty block comment, `Scanner.java:1399-1403`).
#[must_use]
pub fn scan_doc_comments(src: &str) -> Vec<RawComment> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' | b'\'' => i = skip_string(bytes, i),
            b'/' if bytes.get(i + 1) == Some(&b'/') => i = skip_line_comment(bytes, i),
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Doc,
    Star,
    Tag,
}

/// Build the scanner doctext for one raw `/** … */` comment
/// (`Scanner.java:1426-1570`). Unterminated comments (no closing
/// `*/` in `raw`) stop at end of input like the scanner's EOF
/// error path, keeping whatever segments were opened.
#[must_use]
pub fn doctext(raw: &str) -> String {
    let inner = raw
        .strip_prefix("/**")
        .and_then(|rest| rest.strip_suffix("*/"))
        .unwrap_or(raw.strip_prefix("/**").unwrap_or(raw));
    let chars: Vec<char> = inner.chars().collect();
    // The scanner creates the buffer lazily with the initial
    // "description" tag (`getDocTextBuffer`); every path that
    // creates it does so with that tag, so eager init is equal.
    let mut text = String::from("<description><![CDATA[");
    let mut tag = String::from("description");
    let mut state = State::Doc;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match state {
            State::Doc => match c {
                '*' => state = State::Star,
                '@' => {
                    if !tag.is_empty() {
                        let _ = write!(text, "]]></{tag}>");
                    }
                    tag.clear();
                    state = State::Tag;
                }
                '\r' | '\n' => text.push('\n'),
                _ => text.push(c),
            },
            State::Star => match c {
                '*' => {}
                _ => state = State::Doc, // char consumed and dropped
            },
            State::Tag => match c {
                '*' => state = State::Star,
                ' ' | '\t' | '\r' | '\n' => {
                    while i < chars.len() && (chars[i] == ' ' || chars[i] == '\t') {
                        i += 1;
                    }
                    if !tag.is_empty() {
                        let _ = write!(text, "\n<{tag}><![CDATA[");
                    }
                    state = State::Doc;
                }
                _ => tag.push(c),
            },
        }
    }
    if !tag.is_empty() {
        let _ = write!(text, "]]></{tag}>");
    }
    text
}

/// Doctext of the doc comment attached to a definition whose
/// keyword starts at `keyword_offset`: the nearest preceding doc
/// comment whose intervening text is only whitespace, comments,
/// `[...]` metadata, and attribute identifiers.
#[must_use]
pub fn doc_for_offset(src: &str, comments: &[RawComment], keyword_offset: usize) -> Option<String> {
    let candidate = comments
        .iter()
        .filter(|c| c.end <= keyword_offset)
        .max_by_key(|c| c.end)?;
    intervening_ok(&src[candidate.end..keyword_offset]).then(|| doctext(&candidate.text))
}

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
