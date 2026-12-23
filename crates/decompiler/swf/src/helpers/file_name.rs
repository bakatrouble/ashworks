// SPDX-License-Identifier: LGPL-3.0-or-later
//! File-name sanitization (`com.jpexs.helpers.Helper.makeFileName`,
//! `helpers/Helper.java:1004-1038`): shared leaf helper for
//! exporters and the dotted-chain file-path form.

/// Windows reserved filename stems prepended with `_` when the
/// whole name matches (Java `invalidFilenamesParts`).
const INVALID_FILENAME_PARTS: &[&str] = &[
    "CON", "PRN", "AUX", "CLOCK$", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
    "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Sanitize a file name (Java `Helper.makeFileName`,
/// `helpers/Helper.java:1004-1038`): control chars and
/// `\ /: * ? " < > |` become `%XX`; a trailing space/`.'`
/// becomes `%20`/`%2E`; reserved stems get a `_` prefix; the
/// empty name becomes `"unnamed"`.
#[must_use]
pub fn make_file_name(name: &str) -> String {
    let mut sb = String::new();
    for ch in name.chars() {
        let code = ch as u32;
        let invalid =
            code < 32 || matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
        if code < 256 && invalid {
            let _ = core::fmt::Write::write_fmt(&mut sb, format_args!("%{code:02X}"));
        } else {
            sb.push(ch);
        }
    }
    if sb.ends_with(' ') {
        sb.pop();
        sb.push_str("%20");
    } else if sb.ends_with('.') {
        sb.pop();
        sb.push_str("%2E");
    }
    // Java (Helper.java:1028): prefix when the name equals a
    // reserved stem (the `startsWith(".")` arm can never fire,
    // upstream quirk preserved by the equality-only check).
    for inv in INVALID_FILENAME_PARTS {
        if sb == *inv {
            sb = format!("_{sb}");
        }
    }
    if sb.is_empty() {
        sb = "unnamed".to_string();
    }
    sb
}
