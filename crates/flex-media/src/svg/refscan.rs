//! Byte-scan of same-document `url(#id)` paint/clip/mask/filter
//! references and `id` definitions in SVG source (no XML parser).
//! `<style>` element content is not scanned (same residual as the
//! clip/mask scan since the clip/mask lane).

/// Which referencing attribute a `url(#id)` came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefKind {
    ClipPath,
    Mask,
    Fill,
    Stroke,
    Filter,
}

/// One same-document `url(#id)` reference found in the source:
/// byte position of the carrying tag, referenced id, carrying element
/// name (original case), and attribute kind.
pub(crate) type SvgRef = (usize, String, String, RefKind);

/// Extract a quoted attribute value from a tag span (bytes), searching
/// the ASCII-lowercased copy for `name` so positions line up.
pub(crate) fn attr_value<'a>(tag: &'a [u8], lower: &[u8], name: &[u8]) -> Option<&'a [u8]> {
    let mut from = 0;
    while let Some(hit) = lower[from..]
        .windows(name.len())
        .position(|w| w == name)
        .map(|p| p + from)
    {
        let after = hit + name.len();
        let mut i = after;
        while i < lower.len() && matches!(lower[i], b' ' | b'\t' | b'\n' | b'\r') {
            i += 1;
        }
        if i < lower.len() && lower[i] == b'=' {
            i += 1;
            while i < lower.len() && matches!(lower[i], b' ' | b'\t' | b'\n' | b'\r') {
                i += 1;
            }
            if i < lower.len() && matches!(lower[i], b'"' | b'\'') {
                let quote = lower[i];
                let start = i + 1;
                let end = tag[start..]
                    .iter()
                    .position(|&b| b == quote)
                    .map_or(tag.len(), |p| p + start);
                return Some(&tag[start..end]);
            }
            return None;
        }
        from = after;
    }
    None
}

/// Fragment id inside a CSS `url(...)` (same-document references only).
/// A fallback paint after the closing paren (`url(#x) red`) still
/// resolves through the referenced paint server in Batik, so only
/// the `url(...)` head is read. Values without the `url(` wrapper
/// (`#ff0000` colors, `none`) are not references.
pub(crate) fn url_fragment(value: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(value).trim().to_string();
    let inner = text
        .strip_prefix("url(")
        .and_then(|rest| rest.split(')').next())?
        .trim();
    let inner = inner
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| inner.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(inner)
        .trim()
        .to_string();
    inner.strip_prefix('#').map(str::to_string)
}

/// Collect same-document `url(#id)` references from `clip-path` /
/// `mask` / `fill` / `stroke` / `filter` presentation attributes and
/// the corresponding `style` properties. Byte-scan only (no XML
/// parser): tag spans are `<name ...>` slices.
pub(crate) fn svg_refs(xml: &[u8]) -> Vec<SvgRef> {
    let lower = xml.to_ascii_lowercase();
    let mut refs = Vec::new();
    let mut i = 0;
    while i < xml.len() {
        let lt = match lower[i..].iter().position(|&b| b == b'<') {
            Some(p) => p + i,
            None => break,
        };
        // Skip comments, declarations, closing tags.
        if lower[lt..].starts_with(b"<!--") {
            i = lower[lt..]
                .windows(3)
                .position(|w| w == b"-->")
                .map_or(xml.len(), |p| p + lt + 3);
            continue;
        }
        if matches!(lower.get(lt + 1), Some(b'/' | b'!' | b'?')) {
            i = lt + 1;
            continue;
        }
        let gt = lower[lt..]
            .iter()
            .position(|&b| b == b'>')
            .map_or(xml.len(), |p| p + lt + 1);
        let tag = &xml[lt..gt];
        let tag_lower = &lower[lt..gt];
        let name_end = tag_lower
            .iter()
            .position(|&b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'>'))
            .unwrap_or(tag_lower.len());
        let tag_name = String::from_utf8_lossy(&tag[1..name_end.max(1)]).into_owned();
        for (attr, kind) in [
            (&b"clip-path"[..], RefKind::ClipPath),
            (&b"mask"[..], RefKind::Mask),
            (&b"fill"[..], RefKind::Fill),
            (&b"stroke"[..], RefKind::Stroke),
            (&b"filter"[..], RefKind::Filter),
        ] {
            if let Some(value) = attr_value(tag, tag_lower, attr)
                && let Some(id) = url_fragment(value)
            {
                refs.push((lt, id, tag_name.clone(), kind));
                continue;
            }
            // style="... clip-path: url(#x) ..." / mask: url(#x)
            if let Some(style) = attr_value(tag, tag_lower, b"style") {
                let style_lower = style.to_ascii_lowercase();
                let mut from = 0;
                while let Some(hit) = style_lower[from..]
                    .windows(attr.len())
                    .position(|w| w == attr)
                    .map(|p| p + from)
                {
                    let after = hit + attr.len();
                    let mut j = after;
                    while j < style_lower.len() && matches!(style_lower[j], b' ' | b'\t') {
                        j += 1;
                    }
                    if j < style_lower.len() && style_lower[j] == b':' {
                        let rest = &style[j + 1..];
                        let end = rest.iter().position(|&b| b == b';').unwrap_or(rest.len());
                        if let Some(id) = url_fragment(&rest[..end]) {
                            refs.push((lt, id, tag_name.clone(), kind));
                            break;
                        }
                    }
                    from = after;
                }
            }
        }
        i = gt;
    }
    refs
}

/// All `id="..."` values defined in the document (byte-scan).
pub(crate) fn defined_ids(xml: &[u8]) -> std::collections::HashSet<String> {
    let lower = xml.to_ascii_lowercase();
    let mut ids = std::collections::HashSet::new();
    let mut from = 0;
    while let Some(hit) = lower[from..]
        .windows(4)
        .position(|w| w == b" id=" || w == b"\tid=" || w == b"\nid=" || w == b"\rid=")
        .map(|p| p + from)
    {
        let mut i = hit + 4;
        while i < lower.len() && matches!(lower[i], b' ' | b'\t' | b'\n' | b'\r') {
            i += 1;
        }
        if i < lower.len() && matches!(lower[i], b'"' | b'\'') {
            let quote = lower[i];
            let start = i + 1;
            if let Some(end_rel) = xml[start..].iter().position(|&b| b == quote) {
                ids.insert(String::from_utf8_lossy(&xml[start..start + end_rel]).into_owned());
                from = start + end_rel;
                continue;
            }
        }
        from = hit + 4;
    }
    ids
}

/// True when `<mask id="...">` has element content (an empty mask is
/// ignored by Java, probed). Source-level approximation of the usvg
/// tree check in [`tree_has_rendered_mask`].
pub(crate) fn mask_definition_nonempty(xml: &[u8], id: &str) -> bool {
    let lower = xml.to_ascii_lowercase();
    let mut from = 0;
    while let Some(hit) = lower[from..]
        .windows(5)
        .position(|w| w == b"<mask")
        .map(|p| p + from)
    {
        let gt_rel = lower[hit..]
            .iter()
            .position(|&b| b == b'>')
            .unwrap_or(lower.len() - hit);
        let gt = hit + gt_rel;
        let tag = &xml[hit..=gt.min(xml.len().saturating_sub(1))];
        let tag_lower = &lower[hit..=gt.min(lower.len().saturating_sub(1))];
        let self_closing = tag_lower.ends_with(b"/>");
        if attr_value(tag, tag_lower, b"id")
            .is_some_and(|v| String::from_utf8_lossy(v).as_ref() == id)
        {
            if self_closing {
                return false;
            }
            let close = lower[gt..]
                .windows(7)
                .position(|w| w == b"</mask>")
                .map_or(lower.len(), |p| p + gt);
            let inner = &xml[gt.min(xml.len())..close.min(xml.len())];
            // Any element start inside counts as content.
            let inner_lower = inner.to_ascii_lowercase();
            let mut j = 0;
            while let Some(p) = inner_lower[j..].iter().position(|&b| b == b'<') {
                let at = p + j;
                if inner_lower[at..].starts_with(b"<!--") {
                    j = inner_lower[at..]
                        .windows(3)
                        .position(|w| w == b"-->")
                        .map_or(inner_lower.len(), |q| q + at + 3);
                    continue;
                }
                if inner_lower.get(at + 1).is_some_and(u8::is_ascii_alphabetic) {
                    return true;
                }
                j = at + 1;
            }
            return false;
        }
        from = gt + 1;
    }
    false
}

/// Byte span of an attribute (name start through closing quote) in a
/// tag span, searching the lowercased copy.
pub(crate) fn attr_span(lower: &[u8], name: &[u8]) -> Option<(usize, usize)> {
    let mut from = 0;
    while let Some(hit) = lower[from..]
        .windows(name.len())
        .position(|w| w == name)
        .map(|p| p + from)
    {
        let mut i = hit + name.len();
        while i < lower.len() && matches!(lower[i], b' ' | b'\t' | b'\n' | b'\r') {
            i += 1;
        }
        if i < lower.len() && lower[i] == b'=' {
            i += 1;
            while i < lower.len() && matches!(lower[i], b' ' | b'\t' | b'\n' | b'\r') {
                i += 1;
            }
            if i < lower.len() && matches!(lower[i], b'"' | b'\'') {
                let quote = lower[i];
                let end = lower[i + 1..]
                    .iter()
                    .position(|&b| b == quote)
                    .map_or(lower.len(), |p| p + i + 2);
                // Back up over preceding whitespace for clean removal.
                let mut start = hit;
                while start > 0 && matches!(lower[start - 1], b' ' | b'\t' | b'\n' | b'\r') {
                    start -= 1;
                }
                return Some((start, end));
            }
        }
        from = hit + name.len();
    }
    None
}

/// Byte span of the style attribute value (inside quotes) in a tag.
pub(crate) fn style_value_span(lower: &[u8]) -> Option<usize> {
    let (s, e) = attr_span(lower, b"style")?;
    // attr span starts at whitespace before name; find opening quote.
    let q = lower[s..e]
        .iter()
        .position(|&b| matches!(b, b'"' | b'\''))?
        + s;
    Some(q + 1)
}
