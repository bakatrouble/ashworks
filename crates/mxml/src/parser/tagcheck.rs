//! Start-tag rescan: Xerces attribute/tag faults over one tag's
//! source slice, plus the post-tag namespace checks.

use std::collections::HashSet;

use super::ParseError;
use super::refs::{char_at, is_name_char, is_nc_name_start, parse_reference, scanner_error};

fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

fn must_be_followed(source: &str, offset: usize, qname: &str) -> ParseError {
    scanner_error(
        source,
        offset,
        format!(
            "Element type \"{qname}\" must be followed by either attribute specifications, \">\" or \"/>\"."
        ),
        false,
    )
}

/// Rescan one start-tag source slice (`source[start]` is `<`, the slice
/// runs to the tag's `>` or the available end) for the Xerces
/// start-tag faults: invalid element name, open-quote expected,
/// `<` in an attribute value, entity faults, `/` not followed by `>`,
/// then the post-tag namespace checks (unbound prefixes, duplicate
/// attributes) reported at the position just past the tag.
/// `bound` holds the prefixes in scope from ancestor elements.
pub(super) fn scan_start_tag(
    source: &str,
    start: usize,
    bound: &HashSet<String>,
) -> Option<ParseError> {
    let bytes = source.as_bytes();
    let mut i = start + 1;
    let name_start = i;
    while i < bytes.len() && !is_ws(bytes[i]) && !matches!(bytes[i], b'/' | b'>' | b'<') {
        i += 1;
    }
    let qname = &source[name_start..i];
    if qname.is_empty() {
        if name_start >= bytes.len() {
            return None;
        }
        // `<` not followed by a name start: stray markup in content
        // (`a < b`), which quick-xml still tries to read as a tag.
        return Some(scanner_error(
            source,
            name_start,
            "Invalid character or markup found. \
             Try surrounding your code with a CDATA block."
                .to_string(),
            true,
        ));
    }
    if let Some(error) = element_name_error(source, name_start, qname) {
        return Some(error);
    }
    let mut attrs: Vec<String> = Vec::new();
    let tag_end;
    loop {
        while i < bytes.len() && is_ws(bytes[i]) {
            i += 1;
        }
        if i >= bytes.len() {
            return None;
        }
        match bytes[i] {
            b'>' => {
                tag_end = i + 1;
                break;
            }
            b'/' => {
                if bytes.get(i + 1) == Some(&b'>') {
                    tag_end = i + 2;
                    break;
                }
                if i + 1 >= bytes.len() {
                    return None;
                }
                return Some(must_be_followed(source, i + 1, qname));
            }
            b'<' => return Some(must_be_followed(source, i, qname)),
            _ => {
                i = match scan_attribute(source, i, qname, &mut attrs) {
                    Ok(next) => next,
                    Err(Some(error)) => return Some(error),
                    Err(None) => return None,
                };
            }
        }
    }
    namespace_checks(source, tag_end, qname, &attrs, bound)
}

/// One attribute specification starting at `i` (the attribute name):
/// `Ok(next)` is just past the closing quote. `Err(None)` means the
/// slice ran out (EOF territory, handled by the caller).
fn scan_attribute(
    source: &str,
    mut i: usize,
    qname: &str,
    attrs: &mut Vec<String>,
) -> Result<usize, Option<ParseError>> {
    let bytes = source.as_bytes();
    let attr_start = i;
    while i < bytes.len() && !is_ws(bytes[i]) && !matches!(bytes[i], b'=' | b'/' | b'>') {
        i += 1;
    }
    let attr_name = &source[attr_start..i];
    while i < bytes.len() && is_ws(bytes[i]) {
        i += 1;
    }
    if bytes.get(i) != Some(&b'=') {
        return Err(None);
    }
    i += 1;
    while i < bytes.len() && is_ws(bytes[i]) {
        i += 1;
    }
    let Some(&quote) = bytes.get(i) else {
        return Err(None);
    };
    if quote != b'"' && quote != b'\'' {
        return Err(Some(scanner_error(
            source,
            i,
            format!(
                "Open quote is expected for attribute \"{attr_name}\" associated with an  element type  \"{qname}\"."
            ),
            false,
        )));
    }
    i += 1;
    loop {
        let Some(&b) = bytes.get(i) else {
            return Err(None);
        };
        if b == quote {
            attrs.push(attr_name.to_string());
            return Ok(i + 1);
        }
        if b == b'<' {
            return Err(Some(scanner_error(
                source,
                i,
                format!(
                    "The value of attribute \"{attr_name}\" associated with an element type \"{qname}\" must not contain the '<' character."
                ),
                false,
            )));
        }
        if b == b'&' {
            match parse_reference(source, i) {
                Ok(next) => i = next,
                Err(error) => return Err(Some(error)),
            }
            continue;
        }
        i += 1;
    }
}

fn element_name_error(source: &str, name_start: usize, qname: &str) -> Option<ParseError> {
    let first = qname.chars().next()?;
    if !is_nc_name_start(first) {
        return Some(scanner_error(
            source,
            name_start,
            "Invalid character or markup found. \
             Try surrounding your code with a CDATA block."
                .to_string(),
            true,
        ));
    }
    let (_, local) = qname.split_once(':')?;
    if local.chars().next().is_some_and(is_nc_name_start) {
        return None;
    }
    let mut end = name_start + qname.len() - local.len();
    while let Some(c) = char_at(source, end) {
        if !is_name_char(c) {
            break;
        }
        end += c.len_utf8();
    }
    Some(scanner_error(
        source,
        end,
        "Element or attribute do not match QName production: QName::=(NCName':')?NCName."
            .to_string(),
        false,
    ))
}

/// Post-tag namespace checks in Xerces order (element prefix, then
/// per-attribute duplicate/unbound), all at the locator position just
/// past the tag's `>`.
fn namespace_checks(
    source: &str,
    tag_end: usize,
    qname: &str,
    attrs: &[String],
    bound: &HashSet<String>,
) -> Option<ParseError> {
    let declared: HashSet<&str> = attrs
        .iter()
        .filter_map(|a| a.strip_prefix("xmlns:"))
        .collect();
    let is_bound = |prefix: &str| {
        prefix.is_empty() || prefix == "xml" || bound.contains(prefix) || declared.contains(prefix)
    };
    if let Some(prefix) = qname.split(':').next().filter(|p| p.len() != qname.len())
        && !is_bound(prefix)
    {
        return Some(scanner_error(
            source,
            tag_end,
            format!("The prefix \"{prefix}\" for element \"{qname}\" is not bound."),
            false,
        ));
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for attr in attrs {
        if !seen.insert(attr.as_str()) {
            let message = if let Some(local) = attr.strip_prefix("xmlns:") {
                format!(
                    "Attribute \"{local}\" bound to namespace \"http://www.w3.org/2000/xmlns/\" was already specified for element \"{qname}\"."
                )
            } else {
                format!("Attribute \"{attr}\" was already specified for element \"{qname}\".")
            };
            return Some(scanner_error(source, tag_end, message, false));
        }
        if let Some(prefix) = attr.split(':').next().filter(|p| p.len() != attr.len())
            && prefix != "xmlns"
            && !is_bound(prefix)
        {
            return Some(scanner_error(
                source,
                tag_end,
                format!(
                    "The prefix \"{prefix}\" for attribute \"{attr}\" associated with an element type \"{qname}\" is not bound."
                ),
                false,
            ));
        }
    }
    None
}
