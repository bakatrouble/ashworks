// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared text-rendering utilities for graph target
//! items (split from `item_tokens` for the layout
//! limit): quoted literals, float spellings, indent
//! and brace composition.

use crate::flash::ecma::number_to_string;

/// AS3/AS2 quoted string literal (the former genco
/// `write_quoted` escape spellings, identical in both
/// language crates): control chars as `\u00xx`,
/// U+2028/U+2029 escaped.
#[must_use]
pub fn quoted_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if c.is_control() => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Float literal spelling (Java `FloatItem` print: ECMA
/// number text plus the `f` suffix when finite).
#[must_use]
pub fn float_literal(value: f64) -> String {
    if value.is_finite() {
        format!("{}f", number_to_string(value))
    } else {
        number_to_string(value)
    }
}

/// Prefix every line of `text` with `levels` of
/// four-space indent (including the first line).
#[must_use]
pub fn indent_text(text: &str, levels: usize) -> String {
    if text.is_empty() {
        return String::new();
    }
    let base = "    ".repeat(levels);
    let mut out = String::with_capacity(text.len() + base.len());
    for (index, part) in text.split_inclusive('\n').enumerate() {
        if index == 0 || !part.starts_with('\n') {
            out.push_str(&base);
        }
        out.push_str(part);
    }
    out
}

/// `{ ... }` block text: `{}` when empty, else
/// `{\n<indented>\n}` (the former genco block rendering).
#[must_use]
pub fn braced_text(body: &str) -> String {
    if body.is_empty() {
        "{}".to_string()
    } else {
        format!("{{\n{}\n}}", indent_text(body, 1))
    }
}
