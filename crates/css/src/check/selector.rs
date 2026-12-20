//! Selector-list validation (unsupported types and conditions).

use super::combinator::{bracket_condition, find_conditions, has_child_combinator, skip_string};
use super::{CheckLevel, CssCheck, CssDiag};

/// Pseudo-elements (`Parser.isPseudoElement`): a single-colon use becomes
/// an unsupported child selector (warning), a double-colon use is a hard
/// `Identifier expected` error.
pub(crate) fn is_pseudo_element(name: &str) -> bool {
    name.eq_ignore_ascii_case("after")
        || name.eq_ignore_ascii_case("before")
        || name.eq_ignore_ascii_case("first-letter")
        || name.eq_ignore_ascii_case("first-line")
}

/// Length/time units Batik tokenizes as such (`Descriptor` only accepts
/// these plus bare integers, reals, strings, idents, colors and known
/// functions; anything else is `ValueNotSupported`).
pub(crate) fn is_known_unit(unit: &str) -> bool {
    matches!(unit, "px" | "pt" | "pc" | "in" | "cm" | "mm" | "ms" | "s")
}

/// Strip `prefix|` qualifiers for the `selector.toString()` display form.
pub(crate) fn display_selector(selector: &str) -> String {
    let mut out = String::new();
    let bytes = selector.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'|' {
            // Drop a preceding `prefix` (identifier immediately before `|`).
            let mut s = out.len();
            while s > 0 {
                let c = out.as_bytes()[s - 1];
                if c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || c == b'*' {
                    s -= 1;
                } else {
                    break;
                }
            }
            out.truncate(s);
        } else {
            out.push(bytes[i] as char);
        }
        i += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `:name` (single colon, not `::`) where `name` is a pseudo-element.
/// Quoted and bracketed regions are skipped.
pub(crate) fn has_pseudo_element(part: &str) -> bool {
    let bytes = part.as_bytes();
    let mut i = 0;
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
                i += 1;
            }
            b'[' => {
                i += 1;
                let mut q: Option<u8> = None;
                while i < bytes.len() {
                    let c = bytes[i];
                    if let Some(qq) = q {
                        if c == b'\\' {
                            i += 1;
                        } else if c == qq {
                            q = None;
                        }
                    } else if c == b'"' || c == b'\'' {
                        q = Some(c);
                    } else if c == b']' {
                        break;
                    }
                    i += 1;
                }
                i += 1;
            }
            b':' if bytes.get(i + 1) != Some(&b':') => {
                let mut j = i + 1;
                while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'-') {
                    j += 1;
                }
                if j > i + 1 && is_pseudo_element(&part[i + 1..j]) {
                    return true;
                }
                i = j;
            }
            _ => i += 1,
        }
    }
    false
}

/// Validate one style-rule selector list, pushing reference diagnostics.
/// `rule_line` is the 1-based line of the `{` (condition warnings always
/// report line 0: the Batik fork never numbers conditional selectors).
pub(crate) fn check_selector(
    out: &mut CssCheck,
    selector: &str,
    rule_line: i32,
    warn_bare_pseudo: bool,
) {
    // Double colon: Batik expects an identifier after the first `:`.
    if has_double_colon(selector) {
        out.diags.push(CssDiag {
            line: rule_line,
            level: CheckLevel::Error,
            sac: true,
            message: "Identifier expected.".to_string(),
        });
        out.parse_error = true;
        return;
    }
    for part in split_selector_list(selector) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        // Child / adjacent combinators and single-colon pseudo-elements are
        // unsupported selector types (descendants are fine).
        if has_child_combinator(part) || has_pseudo_element(part) {
            out.diags.push(CssDiag {
                line: rule_line,
                level: CheckLevel::Warning,
                sac: false,
                message: format!(
                    "CSS selector type is not supported: '{}'",
                    display_selector(part)
                ),
            });
            continue;
        }
        // Attribute conditions and pseudo-class functions are unsupported
        // conditions (reported at line 0: the fork never numbers
        // conditional selectors).
        for condition in find_conditions(part, warn_bare_pseudo) {
            out.diags.push(CssDiag {
                line: 0,
                level: CheckLevel::Warning,
                sac: false,
                message: format!("CSS selector condition type is not supported: '{condition}'"),
            });
        }
    }
}

/// `::` outside strings, brackets and parens.
pub(crate) fn has_double_colon(selector: &str) -> bool {
    let bytes = selector.as_bytes();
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
            b':' if depth == 0 && bytes.get(i + 1) == Some(&b':') => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

/// Split a selector list on top-level commas.
pub(crate) fn split_selector_list(selector: &str) -> Vec<&str> {
    let bytes = selector.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut i = 0;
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
            b',' if depth == 0 => {
                parts.push(&selector[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    parts.push(&selector[start..]);
    parts
}

/// First namespace prefix used as `prefix|Type` in `selector` that has no
/// matching `@namespace` declaration (`None` when every prefix resolves).
/// Strings, `[...]` groups and parens are skipped; a bare `|Type`
/// (no-namespace selector) and the `*|` universal qualifier always
/// resolve. Mirrors `StyleDef`/`StyleModule` failing the sheet with
/// `Unable to find resource: unresolved.namespace`.
pub(crate) fn unresolved_prefix(selector: &str, declared: &[String]) -> Option<String> {
    let bytes = selector.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' | b'\'' => i = skip_string(bytes, i),
            b'[' => {
                let (_, next) = bracket_condition(selector, i);
                i = next;
            }
            b'(' => {
                let mut depth = 1usize;
                i += 1;
                while i < bytes.len() && depth > 0 {
                    match bytes[i] {
                        b'"' | b'\'' => i = skip_string(bytes, i).saturating_sub(1),
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                }
            }
            _ => {
                if bytes[i] == b'|' {
                    let mut s = i;
                    while s > 0 {
                        let c = bytes[s - 1];
                        if c.is_ascii_alphanumeric() || c == b'_' || c == b'-' {
                            s -= 1;
                        } else {
                            break;
                        }
                    }
                    let prefix = &selector[s..i];
                    if !prefix.is_empty() && prefix != "*" && !declared.iter().any(|d| d == prefix)
                    {
                        return Some(prefix.to_string());
                    }
                    i += 1;
                } else {
                    i += 1;
                }
            }
        }
    }
    None
}
