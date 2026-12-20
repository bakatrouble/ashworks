//! Raw-text scanning primitives for stylesheet validation.

/// Strip `/* */` comments, replacing them with spaces (length-preserving,
/// so byte offsets stay valid).
pub(crate) fn strip_comments(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let mut j = i + 2;
            while j + 1 < bytes.len() && !(bytes[j] == b'*' && bytes[j + 1] == b'/') {
                j += 1;
            }
            let end = (j + 2).min(bytes.len());
            for _ in i..end {
                out.push(' ');
            }
            i = end;
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

/// 1-based line number of byte `offset` in `text`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "stylesheets are far smaller than i32::MAX lines"
)]
pub(crate) fn line_of(text: &str, offset: usize) -> i32 {
    (text[..offset.min(text.len())]
        .bytes()
        .filter(|&b| b == b'\n')
        .count()
        + 1) as i32
}

/// Line number of the first non-space token at or after `offset`; the EOF
/// line (past the last newline) when only whitespace follows. Mirrors the
/// Batik recovery position after an ignorable at-rule.
pub(crate) fn next_content_line(text: &str, offset: usize) -> i32 {
    let rest = &text[offset.min(text.len())..];
    let advance = rest
        .find(|c: char| !c.is_whitespace())
        .unwrap_or(rest.len());
    line_of(text, offset + advance)
}

/// Find the matching close brace for the `{` at `open`, string-aware.
/// Returns the offset just past `}` (or `None` when unbalanced).
pub(crate) fn match_brace(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut i = open;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 1;
            } else if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(i + 1);
            }
        }
        i += 1;
    }
    None
}

/// Read an `@name` at-rule header starting at `at` (which points at `@`).
/// Returns `(name, terminator, header_end)`: `terminator` is true for a `{`
/// block, false for `;`-termination, and `None` when the header runs into
/// EOF or `}` (silently ignorable, matching the scanner).
pub(crate) fn at_rule_header(text: &str, at: usize) -> Option<(String, Option<bool>, usize)> {
    let bytes = text.as_bytes();
    let mut i = at + 1;
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') {
        i += 1;
    }
    if i == at + 1 {
        return None;
    }
    let name = text[at + 1..i].to_ascii_lowercase();
    let mut quote: Option<u8> = None;
    let mut j = i;
    while j < bytes.len() {
        let b = bytes[j];
        if let Some(q) = quote {
            if b == b'\\' {
                j += 1;
            } else if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'{' {
            return Some((name, Some(true), j));
        } else if b == b';' {
            return Some((name, Some(false), j));
        } else if b == b'}' {
            return None;
        }
        j += 1;
    }
    None
}

/// Split a declaration block (without the braces) into `(line, name, value)`
/// entries, string-aware. `base` is the block's starting offset in the file.
pub(crate) fn split_declarations(
    block: &str,
    base: usize,
    file: &str,
) -> Vec<(i32, String, String)> {
    let mut out = Vec::new();
    let bytes = block.as_bytes();
    let mut start = 0usize;
    let mut quote: Option<u8> = None;
    let mut depth = 0usize;
    let mut i = 0;
    let flush = |out: &mut Vec<(i32, String, String)>, piece: &str, off: usize| {
        let trimmed = piece.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(colon) = trimmed.find(':') {
            let name = trimmed[..colon].trim().to_string();
            let value = trimmed[colon + 1..].trim().to_string();
            if !name.is_empty() {
                // Line of the property name itself (not of leading space).
                let lead = piece.len() - piece.trim_start().len();
                out.push((line_of(file, off + lead), name, value));
            }
        }
    };
    while i <= bytes.len() {
        let end = i == bytes.len();
        // An unterminated string still terminates the declaration at the
        // block end (Batik reports the value error at EOF).
        if end {
            flush(&mut out, &block[start..], base + start);
            break;
        }
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'(' {
            depth += 1;
        } else if b == b')' {
            depth = depth.saturating_sub(1);
        } else if b == b';' && depth == 0 {
            flush(&mut out, &block[start..i], base + start);
            start = i + 1;
        }
        i += 1;
    }
    out
}

/// Strip balanced `(...)` groups and quoted strings from a declaration
/// value, leaving top-level tokens for the dimension scan.
pub(crate) fn strip_groups_and_strings(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' || b == b'\'' {
            let q = b;
            i += 1;
            while i < bytes.len() && bytes[i] != q {
                if bytes[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
            out.push(' ');
        } else if b == b'(' {
            let mut depth = 1usize;
            i += 1;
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
            out.push(' ');
        } else {
            out.push(b as char);
            i += 1;
        }
    }
    out
}

/// A `.` in a Flex function value that Batik would tokenize as DOT
/// (outside strings, not part of a number like `1.5` or `.5`).
pub(crate) fn has_bare_dot(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' || b == b'\'' {
            let q = b;
            i += 1;
            while i < bytes.len() && bytes[i] != q {
                if bytes[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
        } else if b == b'.' {
            let prev_digit = i > 0 && bytes[i - 1].is_ascii_digit();
            let next_digit = bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
            if !prev_digit && !next_digit {
                return true;
            }
            // A digit on exactly one side (`a.5`, `1.x`) is still a DOT
            // token in Batik (only digit-dot-digit folds into a number).
            if prev_digit != next_digit {
                return true;
            }
            i += 1;
        } else {
            i += 1;
        }
    }
    false
}
