// SPDX-License-Identifier: LGPL-3.0-or-later
//! String-literal escaping for ActionScript /
//! PCode output (Java `Helper.escapePCodeString` /
//! `Helper.escapeActionScriptString`): leaf-side
//! pure helpers shared by the SWF container layer
//! and the graph rendering engine.

/// Escapes a string for PCode output (Java
/// `Helper.escapePCodeString`).
#[must_use]
pub fn escape_pcode_string(value: &str) -> String {
    let mut ret = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\n' => ret.push_str("\\n"),
            '\r' => ret.push_str("\\r"),
            '\t' => ret.push_str("\\t"),
            '\u{8}' => ret.push_str("\\b"),
            '\u{c}' => ret.push_str("\\f"),
            '\\' => ret.push_str("\\\\"),
            '"' => ret.push_str("\\\""),
            '\'' => ret.push_str("\\'"),
            c if (c as u32) < 32 => {
                let _ = core::fmt::Write::write_fmt(&mut ret, format_args!("\\x{:02x}", c as u32));
            }
            c => ret.push(c),
        }
    }
    ret
}

/// Escapes a string for ActionScript output (Java
/// `Helper.escapeActionScriptString`).
#[must_use]
pub fn escape_action_script_string(value: &str) -> String {
    let mut ret = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\n' => ret.push_str("\\n"),
            '\r' => ret.push_str("\\r"),
            '\t' => ret.push_str("\\t"),
            '\u{0008}' => ret.push_str("\\b"),
            '\u{000c}' => ret.push_str("\\f"),
            '\\' => ret.push_str("\\\\"),
            '"' => ret.push_str("\\\""),
            '\'' => ret.push_str("\\'"),
            c if (c as u32) < 32 => {
                use std::fmt::Write as _;
                let _ = write!(ret, "\\x{:02x}", c as u32);
            }
            c => ret.push(c),
        }
    }
    ret
}
