//! Referenced-file scanning for cache content fingerprints:
//! literal `include "..."`, `source="..."` and `url(...)` targets
//! in source text, resolved beside the source file.

use std::path::{Path, PathBuf};

use crate::Source;

pub(crate) fn resolve_reference(source: &Source, literal: &str) -> PathBuf {
    let path = Path::new(literal);
    if path.is_absolute() {
        return path.to_path_buf();
    }
    let base = source.file_path.as_ref().map_or_else(
        || Path::new(&source.name).parent().map(Path::to_path_buf),
        |file| file.parent().map(Path::to_path_buf),
    );
    match base {
        Some(dir) => dir.join(path),
        None => path.to_path_buf(),
    }
}

/// Literal file references in source text, in first-seen order.
pub(crate) fn scan_literals(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |literal: &str| {
        if !literal.is_empty() && !literal.contains('\n') && !out.iter().any(|seen| seen == literal)
        {
            out.push(literal.to_string());
        }
    };
    for literal in quoted_after(text, "include") {
        push(&literal);
    }
    for literal in quoted_after(text, "source=") {
        push(&literal);
    }
    for literal in url_literals(text) {
        push(&literal);
    }
    out
}

fn word_at(text: &str, at: usize, len: usize) -> bool {
    let before = text[..at].chars().next_back();
    let after = text.get(at + len..).and_then(|rest| rest.chars().next());
    let blocks =
        |ch: Option<char>| ch.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    !blocks(before) && !blocks(after)
}

/// The quoted string following each word-bounded `keyword` occurrence
/// within a short window (an `include "file";` directive or a
/// `source="..."` attribute).
fn quoted_after(text: &str, keyword: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = text[from..].find(keyword) {
        let at = from + rel;
        from = at + keyword.len();
        if !word_at(text, at, keyword.len()) {
            continue;
        }
        let window = &text[from..];
        let Some(open_rel) = window.find(['"', '\'']) else {
            continue;
        };
        if open_rel > 64 {
            continue;
        }
        let quote = window.as_bytes()[open_rel];
        let rest = &window[open_rel + 1..];
        if let Some(close) = rest.find(quote as char) {
            out.push(rest[..close].to_string());
        }
    }
    out
}

fn url_literals(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = text[from..].find("url(") {
        let at = from + rel;
        if !word_at(text, at, 4) {
            from = at + 4;
            continue;
        }
        let rest = text[at + 4..].trim_start();
        if let Some(quoted) = rest.strip_prefix(['"', '\'']) {
            let quote = rest.chars().next().unwrap_or('"');
            if let Some(close) = quoted.find(quote) {
                out.push(quoted[..close].to_string());
            }
        } else if let Some(close) = rest.find(')') {
            out.push(rest[..close].trim().to_string());
        }
        from = at + 4;
    }
    out
}
