//! Selector shapes the Batik-parity check reports itself.
//!
//! The tolerant parser keeps these selectors compilable, so this module
//! owns the only diagnostic for them: [`check_owns_warning`] tells the
//! driver when to suppress its port-only `unsupported selector` warning.

use super::selector::is_pseudo_element;

/// Whether the Batik-parity check path reports this raw selector part
/// itself (child/adjacent combinator or `[...]`/`:pseudo()` condition):
/// the tolerant parser must keep the rule compilable and emit no
/// port-only `unsupported selector` warning for these, or stderr gains
/// a line the reference never prints.
pub(crate) fn check_owns_warning(part: &str) -> bool {
    has_child_combinator(part) || !find_conditions(part, false).is_empty()
}

/// Top-level `>`, `+` or `~` combinators (outside brackets/parens/strings).
pub(crate) fn has_child_combinator(part: &str) -> bool {
    let bytes = part.as_bytes();
    let mut i = 0;
    let mut depth = 0i32;
    while i < bytes.len() {
        match bytes[i] {
            b'"' | b'\'' => {
                let q = bytes[i];
                i += 1;
                while i < bytes.len() && bytes[i] != q {
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'[' | b'(' => depth += 1,
            b']' | b')' => depth -= 1,
            b'>' | b'+' | b'~' if depth == 0 => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

/// Condition displays: `[...]` groups plus `:name(...)` functions.
/// Skip a quoted string starting at `pos` (which points at the quote);
/// returns the offset just past the closing quote.
pub(crate) fn skip_string(bytes: &[u8], pos: usize) -> usize {
    let quote = bytes[pos];
    let mut idx = pos + 1;
    while idx < bytes.len() && bytes[idx] != quote {
        if bytes[idx] == b'\\' {
            idx += 1;
        }
        idx += 1;
    }
    idx + 1
}

/// Scan one `[...]` condition starting at `open`; returns the condition
/// text and the resume offset.
pub(crate) fn bracket_condition(part: &str, open: usize) -> (String, usize) {
    let bytes = part.as_bytes();
    let mut pos = open + 1;
    let mut str_open: Option<u8> = None;
    while pos < bytes.len() {
        let byte = bytes[pos];
        if let Some(active) = str_open {
            if byte == b'\\' {
                pos += 1;
            } else if byte == active {
                str_open = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            str_open = Some(byte);
        } else if byte == b']' {
            break;
        }
        pos += 1;
    }
    let end = (pos + 1).min(bytes.len());
    (part[open..end].to_string(), end)
}

/// Scan one `:name(...)` condition starting at the `:`; returns the
/// condition text and the resume offset, or `None` when it is not a
/// pseudo-class function.
pub(crate) fn paren_condition(part: &str, colon: usize) -> Option<(String, usize)> {
    let bytes = part.as_bytes();
    let mut end = colon + 1;
    while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'-') {
        end += 1;
    }
    if end == colon + 1 || bytes.get(end) != Some(&b'(') {
        return None;
    }
    if is_pseudo_element(&part[colon + 1..end]) {
        return None;
    }
    let mut pos = end + 1;
    let mut depth = 1i32;
    let mut str_open: Option<u8> = None;
    while pos < bytes.len() && depth > 0 {
        let byte = bytes[pos];
        if let Some(active) = str_open {
            if byte == b'\\' {
                pos += 1;
            } else if byte == active {
                str_open = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            str_open = Some(byte);
        } else if byte == b'(' {
            depth += 1;
        } else if byte == b')' {
            depth -= 1;
        }
        pos += 1;
    }
    Some((part[colon..pos].to_string(), pos))
}

pub(crate) fn find_conditions(part: &str, warn_bare_pseudo: bool) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = part.as_bytes();
    let mut idx = 0;
    while idx < bytes.len() {
        match bytes[idx] {
            b'"' | b'\'' => idx = skip_string(bytes, idx),
            b'[' => {
                let (condition, next) = bracket_condition(part, idx);
                out.push(condition);
                idx = next;
            }
            b':' if bytes.get(idx + 1) != Some(&b':') => {
                if let Some((condition, next)) = paren_condition(part, idx) {
                    out.push(condition);
                    idx = next;
                } else if warn_bare_pseudo {
                    // Legacy Flex 3 mode: bare pseudo-classes are
                    // unsupported conditions too (advanced mode
                    // supports them).
                    let mut end = idx + 1;
                    while end < bytes.len()
                        && (bytes[end].is_ascii_alphanumeric()
                            || bytes[end] == b'-'
                            || bytes[end] == b'_')
                    {
                        end += 1;
                    }
                    if end > idx + 1 {
                        out.push(part[idx..end].to_string());
                        idx = end;
                    } else {
                        idx += 1;
                    }
                } else {
                    idx += 1;
                }
            }
            _ => idx += 1,
        }
    }
    out
}
