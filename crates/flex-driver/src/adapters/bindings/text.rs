//! Textual helpers for binding warnings: square-bracket access roots
//! (`UnableToDetectSquareBracketChanges`), `<fx:Binding>` chains, and
//! `id` → component-class resolution for the two-way destination
//! watch (`UnableToDetectChanges`).

use std::collections::HashMap;

use super::scrape::{blanked_for_bindings, tag_end};

/// Byte mask of string-literal and comment spans in an AS expression.
fn masked_spans(bytes: &[u8]) -> Vec<bool> {
    let mut masked = vec![false; bytes.len()];
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' | b'\'' => {
                let quote = bytes[i];
                while i < bytes.len() {
                    masked[i] = true;
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        masked[i + 1] = true;
                        i += 2;
                        continue;
                    }
                    let done = bytes[i] == quote;
                    i += 1;
                    if done {
                        break;
                    }
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    masked[i] = true;
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                while i < bytes.len() {
                    masked[i] = true;
                    if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                        masked[i + 1] = true;
                        i += 2;
                        break;
                    }
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    masked
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

fn skip_ws_left(bytes: &[u8], mut pos: usize) -> usize {
    while pos > 0 && bytes[pos - 1].is_ascii_whitespace() {
        pos -= 1;
    }
    pos
}

/// Index of the opener matching the closer at `close` (masked bytes
/// ignored), or 0 when unbalanced.
fn matching_open(bytes: &[u8], masked: &[bool], close: usize) -> usize {
    let (open, shut) = match bytes[close] {
        b']' => (b'[', b']'),
        _ => (b'(', b')'),
    };
    let mut depth = 0usize;
    let mut i = close;
    loop {
        let byte = bytes[i];
        if !masked[i] && byte == shut {
            depth += 1;
        } else if !masked[i] && byte == open {
            depth -= 1;
            if depth == 0 {
                return i;
            }
        }
        if i == 0 {
            return 0;
        }
        i -= 1;
    }
}

/// Root identifier of the member/call chain ending just before the
/// `[` at `bracket` (empty for non-identifier bases such as an array
/// literal or call result, which the reference still warns on).
fn chain_root(bytes: &[u8], masked: &[bool], bracket: usize) -> String {
    let mut end = bracket;
    let mut fallback = String::new();
    loop {
        let pos = skip_ws_left(bytes, end);
        if pos == 0 {
            return fallback;
        }
        let byte = bytes[pos - 1];
        if masked[pos - 1] {
            return fallback;
        }
        if byte == b']' || byte == b')' {
            end = matching_open(bytes, masked, pos - 1);
            continue;
        }
        if is_ident_byte(byte) {
            let mut start = pos;
            while start > 0 && is_ident_byte(bytes[start - 1]) {
                start -= 1;
            }
            let ident = String::from_utf8_lossy(&bytes[start..pos]).into_owned();
            let before = skip_ws_left(bytes, start);
            if before >= 2 && &bytes[before - 2..before] == b"::" {
                fallback = ident;
                end = before - 2;
                continue;
            }
            if before >= 1 && bytes[before - 1] == b'.' {
                fallback = ident;
                end = before - 1;
                continue;
            }
            return ident;
        }
        return fallback;
    }
}

/// Root identifier per `[...]` access in `expr`, in order. An array
/// literal (`{[b1, b2]}`) is not a get-expression: Java warns in
/// `DataBindingFirstPassEvaluator.evaluate(GetExpressionNode)`
/// (`DataBindingFirstPassEvaluator.java:538-551`) only for a bracket
/// selector on a base expression, so a `[` with no preceding primary
/// (start, operator, `(` or `,`) is skipped.
pub(crate) fn bracket_roots(expr: &str) -> Vec<String> {
    let bytes = expr.as_bytes();
    let masked = masked_spans(bytes);
    let mut out = Vec::new();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'[' && !masked[index] && is_bracket_access(bytes, &masked, index) {
            out.push(chain_root(bytes, &masked, index));
        }
    }
    out
}

/// `true` when the `[` at `index` selects on a base expression (the
/// preceding significant byte ends an identifier, `]`, `)` or a string
/// literal) rather than opening an array literal.
fn is_bracket_access(bytes: &[u8], masked: &[bool], index: usize) -> bool {
    let prev = skip_ws_left(bytes, index);
    if prev == 0 {
        return false;
    }
    let byte = bytes[prev - 1];
    masked[prev - 1] || is_ident_byte(byte) || matches!(byte, b']' | b')')
}

/// One scanned opening tag in masked markup.
struct TagHit {
    qualified: String,
    tag_text: String,
    line: u32,
}

/// Every opening/empty tag in the binding-masked document, in order.
fn scan_tags(text: &str) -> Vec<TagHit> {
    let masked = blanked_for_bindings(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < masked.len() {
        let Some(rel) = masked.get(i..).and_then(|rest| rest.find('<')) else {
            break;
        };
        let start = i + rel;
        let rest = &masked[start..];
        if rest.starts_with("</") || rest.starts_with("<!") || rest.starts_with("<?") {
            i = start + 1;
            continue;
        }
        let name_len = rest[1..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':')))
            .unwrap_or(rest.len() - 1);
        if name_len == 0 {
            i = start + 1;
            continue;
        }
        let Some(end) = tag_end(&masked, start) else {
            break;
        };
        let line = u32::try_from(masked[..start].bytes().filter(|&b| b == b'\n').count())
            .unwrap_or(u32::MAX)
            .saturating_add(1);
        out.push(TagHit {
            qualified: masked[start + 1..start + 1 + name_len].to_string(),
            tag_text: masked[start..end].to_string(),
            line,
        });
        i = end;
    }
    out
}

/// Boundary-checked `name="value"` extraction from one tag's text.
fn tag_attr(tag: &str, name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut i = 0;
    while i < tag.len() {
        let rel = tag.get(i..).and_then(|rest| rest.find(name))?;
        let at = i + rel;
        let prev_ok = at == 0 || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_');
        let mut j = at + name.len();
        while j < tag.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if !prev_ok || bytes.get(j) != Some(&b'=') {
            i = at + name.len();
            continue;
        }
        j += 1;
        while j < tag.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        let Some(q) = bytes.get(j).copied().filter(|&b| b == b'"' || b == b'\'') else {
            i = j;
            continue;
        };
        let value_start = j + 1;
        let end_rel = tag
            .get(value_start..)
            .and_then(|rest| rest.find(q as char))?;
        return Some(tag[value_start..value_start + end_rel].to_string());
    }
    None
}

fn split_qualified(qualified: &str) -> (String, String) {
    match qualified.split_once(':') {
        Some((prefix, local)) => (prefix.to_string(), local.to_string()),
        None => (String::new(), qualified.to_string()),
    }
}

/// Ids declared on `<fx:XML>` / `<fx:XMLList>` elements (their bracket
/// accesses stay inside the XML expression context — no warning).
pub(crate) fn scrape_xml_ids(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for hit in scan_tags(text) {
        let (prefix, local) = split_qualified(&hit.qualified);
        let _ = prefix;
        if (local == "XML" || local == "XMLList")
            && let Some(id) = tag_attr(&hit.tag_text, "id")
            && !out.contains(&id)
        {
            out.push(id);
        }
    }
    out
}

/// One `<fx:Binding>` element's watched chains.
pub(crate) struct FxBinding {
    pub source: String,
    pub destination: String,
    pub two_way: bool,
    pub line: u32,
}

/// Every `<fx:Binding>` / `<mx:Binding>` element with a `source`.
pub(crate) fn scrape_fx_bindings(text: &str) -> Vec<FxBinding> {
    let mut out = Vec::new();
    for hit in scan_tags(text) {
        let (_, local) = split_qualified(&hit.qualified);
        if local != "Binding" {
            continue;
        }
        let Some(source) = tag_attr(&hit.tag_text, "source") else {
            continue;
        };
        out.push(FxBinding {
            destination: tag_attr(&hit.tag_text, "destination").unwrap_or_default(),
            two_way: tag_attr(&hit.tag_text, "twoWay")
                .is_some_and(|value| value.eq_ignore_ascii_case("true")),
            source,
            line: hit.line,
        });
    }
    out
}

/// `id` → resolved component class (dotted) for every element carrying
/// an `id`, via the root tag's namespace declarations.
pub(crate) fn id_classes(text: &str) -> HashMap<String, String> {
    let hits = scan_tags(text);
    let mut namespaces: HashMap<String, String> = HashMap::new();
    if let Some(root) = hits.first() {
        // `xmlns="uri"` (default) and `xmlns:pre="uri"` declarations.
        let mut rest = root.tag_text.as_str();
        while let Some(at) = rest.find("xmlns") {
            let after = &rest[at + 5..];
            let after = after.trim_start();
            let (prefix, after) = if let Some(stripped) = after.strip_prefix(':') {
                let end = stripped
                    .find(|c: char| c.is_whitespace() || c == '=')
                    .unwrap_or(stripped.len());
                (stripped[..end].to_string(), &stripped[end..])
            } else {
                (String::new(), after)
            };
            if let Some(eq) = after.find('=') {
                let val = after[eq + 1..].trim_start();
                if let Some(q) = val.chars().next().filter(|q| *q == '"' || *q == '\'')
                    && let Some(close) = val[1..].find(q)
                {
                    namespaces
                        .entry(prefix)
                        .or_insert_with(|| val[1..=close].to_string());
                    rest = &val[close + 1..];
                    continue;
                }
            }
            break;
        }
    }
    let mut out = HashMap::new();
    for hit in &hits {
        let Some(id) = tag_attr(&hit.tag_text, "id") else {
            continue;
        };
        let (prefix, local) = split_qualified(&hit.qualified);
        let namespace = namespaces.get(&prefix).cloned().unwrap_or_default();
        let tag = flex_mxml::dom::Tag {
            prefix,
            local: local.clone(),
            namespace,
            line: hit.line,
            col: 0,
            end_line: hit.line,
        };
        if let Some(class) = flex_mxml::r#gen::resolve_tag_class(&tag, None) {
            out.entry(id).or_insert(class);
        } else if local == "XML" || local == "XMLList" {
            out.entry(id).or_insert(local);
        }
    }
    out
}
