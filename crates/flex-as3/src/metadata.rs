//! Metadata scraping: the `asc-frontend` parser drops `[...]` blocks
//! (`skip_metadata`), so the real lowering re-collects them from source
//! text here (mirrors `MetaDataEvaluator`, which re-walks the token
//! stream after parsing).
//!
//! `scrape` finds balanced `[...]` blocks with string awareness and
//! parses each into [`crate::ast::Metadata`]; `attach` assigns the
//! trailing run of blocks to the declaration starting at a member
//! offset (whitespace/attribute words may intervene, nothing else).

use crate::ast::Metadata;

/// One scraped metadata block with its source span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrapedMeta {
    /// Byte offset of `[`.
    pub offset: usize,
    /// Byte offset just past `]`.
    pub end: usize,
    /// Parsed metadata.
    pub meta: Metadata,
}

/// Scan `source` for `[...]` blocks. Never fails: unterminated blocks
/// are skipped (the real parser reports them).
#[must_use]
pub fn scrape(source: &str) -> Vec<ScrapedMeta> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            match parse_block(source, i) {
                Some((end, meta)) => {
                    out.push(ScrapedMeta {
                        offset: i,
                        end,
                        meta,
                    });
                    i = end;
                }
                None => {
                    i += 1;
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Parse one `[...]` block starting at `start` (which points at `[`).
/// Returns the end offset plus metadata, or `None` when the block is
/// unterminated, empty, or not metadata-shaped.
fn parse_block(source: &str, start: usize) -> Option<(usize, Metadata)> {
    let bytes = source.as_bytes();
    let mut i = start + 1;
    let mut depth = 1usize;
    let mut in_str: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => {
                in_str = Some(b);
                i += 1;
            }
            b'[' => {
                depth += 1;
                i += 1;
            }
            b']' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    let inner = &source[start + 1..i - 1];
                    return parse_meta(inner).map(|meta| (i, meta));
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    None
}

/// Parse the inside of `[...]` into [`Metadata`].
/// Shapes: `Id`, `Id("pos")`, `Id(k="v", k2='w', flag)`; a bare
/// non-identifier inside is kept as a positional value.
fn parse_meta(inner: &str) -> Option<Metadata> {
    let inner = inner.trim();
    if inner.is_empty() {
        return None;
    }
    let (id, rest) = match inner.find('(') {
        Some(p) if inner.ends_with(')') => {
            let id = inner[..p].trim();
            let rest = inner[p + 1..inner.len() - 1].trim();
            (id, rest)
        }
        _ => (inner, ""),
    };
    if id.is_empty() || !is_ident(id) {
        return None;
    }
    let mut args = Vec::new();
    let mut positional = Vec::new();
    if !rest.is_empty() {
        for part in split_args(rest) {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            match part.find('=') {
                Some(eq) => {
                    let key = part[..eq].trim();
                    let value = unquote(part[eq + 1..].trim());
                    if is_ident(key) {
                        args.push((key.to_string(), value));
                    } else {
                        positional.push(unquote(part));
                    }
                }
                None => positional.push(unquote(part)),
            }
        }
    }
    Some(Metadata {
        id: id.to_string(),
        args,
        positional,
    })
}

/// Split an arg list on top-level commas (string-aware).
fn split_args(rest: &str) -> Vec<String> {
    let bytes = rest.as_bytes();
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut in_str: Option<u8> = None;
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => {
                in_str = Some(b);
                i += 1;
            }
            b'(' | b'[' => {
                depth += 1;
                i += 1;
            }
            b')' | b']' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b',' if depth == 0 => {
                parts.push(rest[start..i].to_string());
                i += 1;
                start = i;
            }
            _ => {
                i += 1;
            }
        }
    }
    parts.push(rest[start..].to_string());
    parts
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 {
        let b = s.as_bytes();
        if (b[0] == b'"' && b[s.len() - 1] == b'"') || (b[0] == b'\'' && b[s.len() - 1] == b'\'') {
            return s[1..s.len() - 1].to_string();
        }
    }
    s.to_string()
}

/// Gap text between a metadata block end and the next block/member may
/// only hold whitespace and attribute words — no `;`, `{`, `}`, `=`,
/// `(`, quotes or comment markers (those end the previous declaration).
fn gap_allows_words(gap: &str) -> bool {
    if gap.is_empty() {
        return true;
    }
    gap.chars().all(|c| {
        c.is_whitespace()
            || c.is_alphanumeric()
            || c == '_'
            || c == '*'
            || c == ','
            || c == '.'
            || c == ':'
    })
}

/// `attach_with_source` is the entry point taking source.
#[must_use]
pub fn attach_with_source(
    scraped: &[ScrapedMeta],
    source: &str,
    member_offset: usize,
) -> Vec<Metadata> {
    let mut run: Vec<&ScrapedMeta> = Vec::new();
    let mut cursor = member_offset.min(source.len());
    for meta in scraped.iter().rev() {
        if meta.end > cursor {
            continue;
        }
        let gap = &source[meta.end..cursor];
        if gap_allows_words(gap) {
            run.push(meta);
            cursor = meta.offset;
        } else if !run.is_empty() {
            break;
        }
    }
    run.reverse();
    run.into_iter().map(|m| m.meta.clone()).collect()
}
