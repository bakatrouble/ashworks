//! Declaration-value validation.

use super::selector::is_known_unit;
use super::util::{has_bare_dot, strip_groups_and_strings};
use super::{CheckLevel, CssCheck, CssDiag};

/// Function name and raw argument text for the first Flex function call in
/// `value`, if it is one of `Embed` / `ClassReference` /
/// `PropertyReference`.
pub(crate) fn flex_function(value: &str) -> Option<(&str, &str)> {
    for name in ["Embed", "ClassReference", "PropertyReference"] {
        let mut search = value;
        let mut base = 0usize;
        while let Some(at) = search.find(name) {
            let after = &search[at + name.len()..];
            if after.starts_with('(')
                && (at == 0 || {
                    let c = search.as_bytes()[at - 1];
                    !(c.is_ascii_alphanumeric() || c == b'_')
                })
            {
                let open = base + at + name.len();
                let mut depth = 1usize;
                let bytes = value.as_bytes();
                let mut i = open + 1;
                let mut q: Option<u8> = None;
                while i < bytes.len() && depth > 0 {
                    let c = bytes[i];
                    if let Some(qq) = q {
                        if c == b'\\' {
                            i += 1;
                        } else if c == qq {
                            q = None;
                        }
                    } else if c == b'"' || c == b'\'' {
                        q = Some(c);
                    } else if c == b'(' {
                        depth += 1;
                    } else if c == b')' {
                        depth -= 1;
                    }
                    i += 1;
                }
                if depth == 0 {
                    return Some((
                        &value[base + at..base + at + name.len()],
                        &value[open + 1..i - 1],
                    ));
                }
                return None;
            }
            search = after;
            base += at + name.len();
        }
    }
    None
}

/// Validate one declaration value, pushing reference diagnostics.
pub(crate) fn check_value(
    out: &mut CssCheck,
    line: i32,
    prop: &str,
    value: &str,
    is_document: bool,
    eof_line: i32,
) {
    if let Some((name, args)) = flex_function(value) {
        if args.trim().is_empty() {
            out.diags.push(CssDiag {
                line,
                level: CheckLevel::Error,
                sac: true,
                message: "Invalid CSS syntax(Unexpected token: ')').".to_string(),
            });
            out.parse_error = true;
            return;
        }
        if has_bare_dot(args) {
            out.diags.push(CssDiag {
                line,
                level: CheckLevel::Error,
                sac: true,
                message: "Invalid CSS syntax(Unexpected token: '.').".to_string(),
            });
            out.parse_error = true;
            return;
        }
        if name == "PropertyReference" && !is_document {
            out.diags.push(CssDiag {
                line,
                level: CheckLevel::Error,
                sac: false,
                message: "PropertyReference() can only be used in the context of a document."
                    .to_string(),
            });
            return;
        }
    }
    // Unbalanced quotes (Batik scans the string to EOF): the fixed triple.
    if unbalanced_quotes(value) {
        for message in [
            "Unexpected character.",
            "Invalid CSS syntax(Unexpected space).",
            "Unexpected end of file.",
        ] {
            out.diags.push(CssDiag {
                line: eof_line,
                level: CheckLevel::Error,
                sac: true,
                message: message.to_string(),
            });
        }
        out.parse_error = true;
        return;
    }
    // Bad-unit dimension (`Descriptor` has no DIMENSION case).
    if let Some(unit) = bad_dimension(&strip_groups_and_strings(value)) {
        let _ = unit;
        out.diags.push(CssDiag {
            line,
            level: CheckLevel::Error,
            sac: false,
            message: format!("CSS Value for '{prop}' not supported."),
        });
    }
}

/// Odd number of unescaped quotes (single or double) in the value.
pub(crate) fn unbalanced_quotes(value: &str) -> bool {
    let mut single = 0u32;
    let mut double = 0u32;
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'\'' => single += 1,
            b'"' => double += 1,
            _ => {}
        }
        i += 1;
    }
    single % 2 == 1 || double % 2 == 1
}

/// The unit of the first `number+unit` dimension with an unknown unit.
/// Hex colors (`#rrggbb`) and `U+....` unicode ranges are not dimensions.
pub(crate) fn bad_dimension(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'#' {
            // Skip `#` plus the hex run (a color, not a number+unit).
            i += 1;
            while i < bytes.len() && (bytes[i] as char).is_ascii_hexdigit() {
                i += 1;
            }
            continue;
        }
        if (b == b'U' || b == b'u') && bytes.get(i + 1) == Some(&b'+') {
            // Skip a `U+....` range token (validated at transcode time).
            i += 2;
            loop {
                if i < bytes.len()
                    && (bytes[i].is_ascii_hexdigit() || bytes[i] == b'-' || bytes[i] == b'?')
                {
                    i += 1;
                } else if i + 1 < bytes.len()
                    && (bytes[i] == b'U' || bytes[i] == b'u')
                    && bytes[i + 1] == b'+'
                {
                    i += 2;
                } else {
                    break;
                }
            }
            continue;
        }
        if b.is_ascii_digit() || (b == b'.' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            let mut j = i;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                j += 1;
            }
            let mut k = j;
            while k < bytes.len() && bytes[k].is_ascii_alphabetic() {
                k += 1;
            }
            if k > j {
                let unit = value[j..k].to_ascii_lowercase();
                if !is_known_unit(&unit) && unit != "%" {
                    return Some(unit);
                }
            }
            i = k;
        } else {
            i += 1;
        }
    }
    None
}
