//! Referenced-file scanning for cache content fingerprints:
//! literal `include "..."`, `source="..."` (either spacing) and
//! `url(...)` targets in source text, positional `@Embed('…')`
//! files, nested include texts, plus the source-path probe
//! candidates (`generate` reads those through the adapter's
//! source path, slice 3) and `systemFont` families.

use std::path::{Path, PathBuf};

use crate::Source;

/// One text the fingerprint scans: the host source first, then
/// every recursively included file (and, appended by the caller,
/// named-renderer documents). `base` is the directory literals in
/// `text` resolve against (the including file's directory,
/// mirroring the include expansion in `adapters/asc/include.rs`).
pub(crate) struct ReferencedText {
    pub(crate) base: PathBuf,
    pub(crate) text: String,
}

fn host_base(source: &Source) -> PathBuf {
    let parent = |path: &Path| {
        path.parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
    };
    source
        .file_path
        .as_ref()
        .map_or_else(|| parent(Path::new(&source.name)), |file| parent(file))
}

/// The host text plus, recursively (depth-capped, cycle-guarded
/// like `expand_text`), every file its `include "…"` directives
/// name, each with its own directory as resolution base.
pub(crate) fn referenced_texts(source: &Source, host: &str) -> Vec<ReferencedText> {
    let base = host_base(source);
    let mut out = vec![ReferencedText {
        base: base.clone(),
        text: host.to_string(),
    }];
    let mut stack: Vec<PathBuf> = Vec::new();
    collect_includes(&base, host, 0, &mut stack, &mut out);
    out
}

fn collect_includes(
    base: &Path,
    text: &str,
    depth: usize,
    stack: &mut Vec<PathBuf>,
    out: &mut Vec<ReferencedText>,
) {
    const MAX_INCLUDE_DEPTH: usize = 16;
    if depth > MAX_INCLUDE_DEPTH {
        return;
    }
    for literal in quoted_after(text, "include") {
        let candidate = resolve_in_base(base, &literal);
        let canonical = candidate.canonicalize().ok();
        if canonical.as_ref().is_some_and(|key| stack.contains(key)) {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&candidate) else {
            continue;
        };
        let child_base = candidate
            .parent()
            .map_or_else(|| base.to_path_buf(), Path::to_path_buf);
        if let Some(key) = canonical {
            stack.push(key);
        }
        collect_includes(&child_base, &content, depth + 1, stack, out);
        stack.pop();
        out.push(ReferencedText {
            base: child_base,
            text: content,
        });
    }
}

fn resolve_in_base(base: &Path, literal: &str) -> PathBuf {
    let literal = literal.split('#').next().unwrap_or(literal);
    let path = Path::new(literal);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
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
    for literal in attr_literals(text, "source") {
        push(&literal);
    }
    for literal in embed_positional_literals(text) {
        push(&literal);
    }
    for literal in url_literals(text) {
        push(&literal);
    }
    out
}

/// Quoted values of a word-bounded `name` attribute, allowing
/// whitespace around the `=` (`source="…"` and `source = "…"`;
/// CSS `Embed(source = "a.swf")` uses the spaced form).
pub(crate) fn attr_literals(text: &str, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = text[from..].find(name) {
        let at = from + rel;
        from = at + name.len();
        if !word_at(text, at, name.len()) {
            continue;
        }
        let rest = text[from..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            continue;
        };
        let inner = &rest[quote.len_utf8()..];
        if let Some(close) = inner.find(quote) {
            out.push(inner[..close].to_string());
        }
    }
    out
}

/// Positional `@Embed('file')` / `Embed('file')` first arguments
/// (FXG bitmap fills, MXML `@Embed(…)` values without `source=`).
fn embed_positional_literals(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = text[from..].find("Embed(") {
        let at = from + rel;
        from = at + "Embed(".len();
        let before = text[..at].chars().next_back();
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$') {
            continue;
        }
        let rest = text[from..].trim_start();
        let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            continue;
        };
        let inner = &rest[quote.len_utf8()..];
        if let Some(close) = inner.find(quote) {
            out.push(inner[..close].to_string());
        }
    }
    out
}

/// `systemFont="Family"` values (the resolved font file is a
/// `generate` input: `embed_source::resolve_system_font`).
pub(crate) fn system_font_families(text: &str) -> Vec<String> {
    dedup(attr_literals(text, "systemFont"))
}

/// Non-binding `itemRenderer="qname"` values: the named-renderer
/// documents `generate` reads through the source path
/// (`renderers::named`, `flex-mxml/src/gen/renderers.rs:89-93`).
pub(crate) fn renderer_candidates(text: &str) -> Vec<String> {
    dedup(
        attr_literals(text, "itemRenderer")
            .into_iter()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty() && !value.starts_with('{'))
            .collect(),
    )
}

fn dedup(values: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in values {
        if !out.contains(&value) {
            out.push(value);
        }
    }
    out
}

/// Package-form component classes the MXML generator probes over
/// the source path (`child_component_class`, gated by
/// `PackageClassCheck`): `<prefix:Local>` tags whose namespace
/// URI is package-form (`fxg.views.*` → `fxg.views.x0`) or the
/// bare `*` (→ the local name).
pub(crate) fn package_class_candidates(texts: &[ReferencedText]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for rt in texts {
        let decls = xmlns_decls(&rt.text);
        for local in tag_locals(&rt.text) {
            let uri = decls
                .iter()
                .find(|(prefix, _)| *prefix == local.0)
                .map(|(_, uri)| uri.as_str());
            let Some(class) = uri.and_then(|uri| package_form_class(uri, &local.1)) else {
                continue;
            };
            if !out.contains(&class) {
                out.push(class);
            }
        }
    }
    out
}

fn package_form_class(uri: &str, local: &str) -> Option<String> {
    if uri == "*" {
        return Some(local.to_string());
    }
    let package = uri.strip_suffix(".*")?;
    if package.is_empty() || package.contains("://") || package.contains(['/', ' ', ':', '*']) {
        return None;
    }
    Some(format!("{package}.{local}"))
}

/// `(prefix, uri)` from `xmlns:prefix="uri"` / `xmlns="uri"`.
fn xmlns_decls(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = text[from..].find("xmlns") {
        let at = from + rel;
        from = at + "xmlns".len();
        if !word_at(text, at, "xmlns".len()) {
            continue;
        }
        let rest = &text[from..];
        let (prefix, rest) = match rest.strip_prefix(':') {
            Some(after) => {
                let end = after
                    .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')));
                match end {
                    Some(end) => (after[..end].to_string(), &after[end..]),
                    None => continue,
                }
            }
            None => (String::new(), rest),
        };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            continue;
        };
        let inner = &rest[quote.len_utf8()..];
        if let Some(close) = inner.find(quote) {
            out.push((prefix, inner[..close].to_string()));
        }
    }
    out
}

/// `(prefix, local)` of every opening tag (`<p:L/>`, `<L>`).
fn tag_locals(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let next = bytes.get(i + 1).copied();
        if !next.is_some_and(|b| b.is_ascii_alphabetic()) {
            i += 1;
            continue;
        }
        let start = i + 1;
        let mut end = start;
        while end < bytes.len()
            && (bytes[end].is_ascii_alphanumeric()
                || matches!(bytes[end], b'_' | b'-' | b'.' | b':'))
        {
            end += 1;
        }
        let qname = &text[start..end];
        match qname.split_once(':') {
            Some((prefix, local)) => out.push((prefix.to_string(), local.to_string())),
            None => out.push((String::new(), qname.to_string())),
        }
        i = end;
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
/// within a short window (an `include "file";` directive).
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
