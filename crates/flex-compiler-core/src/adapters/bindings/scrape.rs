//! Text scraping for MXML binding validation: Script bodies, `{expr}`
//! bindings and `id` attributes.

/// One `{...}` / `@{...}` binding: the raw expression plus its 1-based
/// MXML line (excerpt is re-read from the source lines on render).
pub(crate) struct Binding {
    pub(crate) expr: String,
    pub(crate) line: u32,
    /// `@{expr}` two-way binding. The reference generates two code
    /// fragments (the reverse setter and the watcher expression) that
    /// both use the expression as a statement-position assignment
    /// target, so a syntax error is reported twice (binding line +
    /// document end) with ASC's directive/attribute wording.
    pub(crate) two_way: bool,
    /// Inside an inline `<fx:Component>` whose root is an
    /// `*ItemRenderer`: the generated class extends the renderer and
    /// inherits its `data` property.
    pub(crate) in_item_renderer: bool,
}

/// Byte ranges of inline `<fx:Component>` / `<mx:Component>` bodies
/// whose root element local name ends with `ItemRenderer`.
fn item_renderer_regions(masked: &str) -> Vec<(usize, usize)> {
    let mut regions = Vec::new();
    for prefix in ["fx", "mx"] {
        let open = format!("<{prefix}:Component");
        let close = format!("</{prefix}:Component");
        let mut search = 0usize;
        while let Some(rel) = masked[search..].find(&open) {
            let start = search + rel;
            let Some(tag_stop) = tag_end(masked, start) else {
                break;
            };
            // Root element local name: first tag after the open tag.
            let mut i = tag_stop;
            while i < masked.len() && masked.as_bytes()[i].is_ascii_whitespace() {
                i += 1;
            }
            let mut is_renderer = false;
            if masked[i..].starts_with('<') {
                let name_start = i + 1;
                let mut j = name_start;
                while j < masked.len()
                    && (masked.as_bytes()[j].is_ascii_alphanumeric()
                        || matches!(masked.as_bytes()[j], b'_' | b'-' | b'.' | b':'))
                {
                    j += 1;
                }
                let name = &masked[name_start..j];
                let local = name.rsplit(':').next().unwrap_or(name);
                is_renderer = local.ends_with("ItemRenderer");
            }
            // Matching close (nested inline components counted).
            let mut depth = 1i32;
            let mut scan = tag_stop;
            let mut end = masked.len();
            while scan < masked.len() {
                if masked[scan..].starts_with(&close) {
                    depth -= 1;
                    if depth == 0 {
                        end = masked[scan..]
                            .find('>')
                            .map_or(masked.len(), |at| scan + at + 1);
                        break;
                    }
                    scan += close.len();
                } else if masked[scan..].starts_with(&open) {
                    depth += 1;
                    scan += open.len();
                } else {
                    scan += 1;
                }
            }
            if is_renderer {
                regions.push((start, end));
            }
            search = tag_stop;
        }
    }
    regions
}

/// Inline bodies of `<fx:Script>` / `<mx:Script>` blocks (CDATA unwrapped),
/// in document order, plus the `source=` paths of external scripts.
/// External (`source=`) scripts have no inline body; callers resolve them
/// against the document directory.
pub(crate) fn script_bodies(text: &str) -> (Vec<String>, Vec<String>) {
    let mut inline = Vec::new();
    let mut external = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let next = ["<fx:Script", "<mx:Script"]
            .into_iter()
            .filter_map(|tag| text[i..].find(tag).map(|at| (at, tag)))
            .min_by_key(|(at, _)| *at);
        let Some((rel, _)) = next else {
            break;
        };
        let open = i + rel;
        let Some(tag_end) = tag_end(text, open) else {
            break;
        };
        let tag = &text[open..tag_end];
        if let Some(path) = script_source(tag) {
            external.push(path);
        }
        if tag.ends_with("/>") {
            i = tag_end;
            continue;
        }
        if script_source(tag).is_some() {
            let inner_start = tag_end;
            let Some(close_rel) = text[inner_start..].find("</") else {
                break;
            };
            i = inner_start + close_rel;
            continue;
        }
        let inner_start = tag_end;
        let Some(close_rel) = text[inner_start..].find("</") else {
            break;
        };
        let mut body = text[inner_start..inner_start + close_rel].to_string();
        if let Some(start) = body.find("<![CDATA[") {
            body = body[start + "<![CDATA[".len()..].to_string();
        }
        if let Some(end) = body.rfind("]]>") {
            body = body[..end].to_string();
        }
        inline.push(body);
        i = inner_start + close_rel;
    }
    (inline, external)
}

/// The `source="path"` of a `<Script>` tag, if any (single/double quotes,
/// whitespace around `=` allowed). Boundary-checked like the other
/// scanners.
fn script_source(tag: &str) -> Option<String> {
    let mut i = 0;
    let bytes = tag.as_bytes();
    while i < bytes.len() {
        if tag.get(i..).is_none() {
            i += 1;
            continue;
        }
        let Some(rel) = tag.get(i..).and_then(|rest| rest.find("source")) else {
            break;
        };
        let at = i + rel;
        let prev_ok = at == 0 || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_');
        let mut j = at + "source".len();
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if !prev_ok || bytes.get(j) != Some(&b'=') {
            i = at + 1;
            continue;
        }
        j += 1;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        let Some(q) = bytes.get(j).copied().filter(|&b| b == b'"' || b == b'\'') else {
            i = j;
            continue;
        };
        let start = j + 1;
        let Some(end_rel) = tag.get(start..).and_then(|rest| rest.find(q as char)) else {
            break;
        };
        let Some(value) = tag.get(start..start + end_rel) else {
            break;
        };
        return Some(value.to_string());
    }
    None
}

/// End offset (just past `>`) of the tag opening at `open`.
pub(crate) fn tag_end(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = open;
    while i < bytes.len() {
        let byte = bytes[i];
        if let Some(q) = quote {
            if byte == b'\\' {
                i += 1;
            } else if byte == q {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b'>' {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

/// Blank the `<fx:Script>`, `<fx:Style>`, `<fx:Metadata>` regions (and XML
/// comments/PIs) with spaces, preserving offsets and line numbers, so the
/// binding scan sees only markup and plain text.
pub(crate) fn blanked_for_bindings(text: &str) -> String {
    let mut buf = text.as_bytes().to_vec();
    // Only ASCII bytes are overwritten (newlines kept), so UTF-8 validity
    // and char boundaries are preserved (see the `from_utf8` fallback).
    let blank = |buf: &mut [u8], start: usize, end: usize| {
        for byte in &mut buf[start..end] {
            if byte.is_ascii() && *byte != b'\n' {
                *byte = b' ';
            }
        }
    };
    for (open_tag, close_tag) in [
        ("<fx:Script", "</"),
        ("<mx:Script", "</"),
        ("<fx:Style", "</"),
        ("<mx:Style", "</"),
        ("<fx:Metadata", "</"),
        ("<mx:Metadata", "</"),
    ] {
        let mut i = 0;
        while i < buf.len() {
            let rest = std::str::from_utf8(&buf[i..]).unwrap_or("");
            let Some(rel) = rest.find(open_tag) else {
                break;
            };
            let open = i + rel;
            let probe = std::str::from_utf8(&buf[open..]).unwrap_or("");
            let Some(end) = tag_end(probe, 0).map(|e| open + e) else {
                break;
            };
            if probe[..end - open].ends_with("/>") {
                blank(&mut buf, open, end);
                i = end;
                continue;
            }
            let after = std::str::from_utf8(&buf[end..]).unwrap_or("");
            let Some(close_rel) = after.find(close_tag) else {
                let len = buf.len();
                blank(&mut buf, open, len);
                break;
            };
            let close_probe = &after[close_rel..];
            let close_end = close_probe
                .find('>')
                .map_or(buf.len(), |at| end + close_rel + at + 1);
            blank(&mut buf, open, close_end);
            i = close_end;
        }
    }
    // Comments and processing instructions never hold bindings.
    let mut i = 0;
    while i < buf.len() {
        let rest = std::str::from_utf8(&buf[i..]).unwrap_or("");
        if rest.starts_with("<!--") {
            // `find("-->")` locates the opener; the block ends past it.
            let end = rest
                .find("-->")
                .map_or(buf.len(), |at| i + at + "-->".len());
            blank(&mut buf, i, end);
            i = end;
        } else if rest.starts_with("<?") {
            let end = rest.find("?>").map_or(buf.len(), |at| i + at + "?>".len());
            blank(&mut buf, i, end);
            i = end;
        } else {
            i += 1;
        }
    }
    String::from_utf8(buf).unwrap_or_else(|_| text.to_string())
}

/// Every `{expr}` / `@{expr}` in markup and plain text, in file order
/// (escaped `\{` is literal text, not a binding). Boundary-checked:
/// byte offsets that land inside a multi-byte sequence skip ahead.
pub(crate) fn scrape_bindings(text: &str) -> Vec<Binding> {
    let masked = blanked_for_bindings(text);
    let renderer_regions = item_renderer_regions(&masked);
    let bytes = masked.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if masked.get(i..).is_none() {
            i += 1;
            continue;
        }
        if bytes[i] != b'{' || (i > 0 && bytes[i - 1] == b'\\') {
            i += 1;
            continue;
        }
        if let Some(close) = match_brace(&masked, i) {
            if let Some(expr) = masked.get(i + 1..close)
                && !expr.trim().is_empty()
            {
                let line = u32::try_from(text[..i].bytes().filter(|&b| b == b'\n').count())
                    .unwrap_or(u32::MAX)
                    .saturating_add(1);
                out.push(Binding {
                    expr: expr.to_string(),
                    line,
                    two_way: i > 0 && bytes[i - 1] == b'@',
                    in_item_renderer: renderer_regions
                        .iter()
                        .any(|&(start, end)| i >= start && i < end),
                });
            }
            i = close + 1;
        } else {
            i += 1;
        }
    }
    out
}

/// Offset of the `}` matching the `{` at `open` (nesting-, string- and
/// escape-aware), or `None` when unbalanced.
fn match_brace(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut i = open;
    while i < bytes.len() {
        let byte = bytes[i];
        if let Some(q) = quote {
            if byte == b'\\' {
                i += 1;
            } else if byte == q {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b'{' {
            depth += 1;
        } else if byte == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Every `id="name"` value in the document that looks like an identifier.
/// Boundary-checked: byte offsets that land inside a multi-byte sequence
/// skip ahead instead of panicking.
pub(crate) fn scrape_ids(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if text.get(i..).is_none() {
            i += 1;
            continue;
        }
        let Some(rel) = text.get(i..).and_then(|rest| rest.find("id")) else {
            break;
        };
        let at = i + rel;
        let prev_ok = at == 0 || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_');
        let mut j = at + "id".len();
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if !prev_ok || bytes.get(j) != Some(&b'=') {
            i = at + 1;
            continue;
        }
        j += 1;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        let Some(q) = bytes.get(j).copied().filter(|&b| b == b'"' || b == b'\'') else {
            i = j;
            continue;
        };
        let start = j + 1;
        let Some(end_rel) = text[start..].find(q as char) else {
            break;
        };
        let value = &text[start..start + end_rel];
        if is_ident(value) && !out.iter().any(|v: &String| v == value) {
            out.push(value.to_string());
        }
        i = start + end_rel + 1;
    }
    out
}

/// Whether `value` is a valid ActionScript identifier.
fn is_ident(value: &str) -> bool {
    let mut chars = value.chars();
    match chars.next() {
        Some(c) if c.is_alphabetic() || c == '_' || c == '$' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}
