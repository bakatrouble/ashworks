// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared exporter plumbing ported from
//! `com.jpexs.helpers.Helper.makeFileName`
//! (`helpers/Helper.java:1004`) and
//! `CharacterTag.getCharacterExportFileName`
//! (`flash/tags/base/CharacterTag.java:139`), as used by every
//! exporter in this package. The Java exporters write files
//! through `RetryTask`/`AbortRetryIgnoreHandler` (app-level
//! dialogs); this port returns `(file_name, bytes)` pairs so the
//! caller owns IO, matching the `script` exporter port style.
//!
//! Documented deferrals: `Configuration.autoDeobfuscateIdentifiers`
//! and `DottedChain.toPrintableString` deobfuscation printing
//! (graph seam) — the raw export/class names are used.

/// Windows reserved filename stems prepended with `_` when the
/// whole name matches (Java `invalidFilenamesParts`).
const INVALID_FILENAME_PARTS: &[&str] = &[
    "CON", "PRN", "AUX", "CLOCK$", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
    "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// One exported file: sanitized name + payload bytes (Java
/// exporters return `List<File>`; the bytes live in the file).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedFile {
    /// File name inside the export folder (already sanitized).
    pub file_name: String,
    /// File payload.
    pub data: Vec<u8>,
}

/// Sanitize a file name (Java `Helper.makeFileName`,
/// `helpers/Helper.java:1004-1038`): control chars and
/// `\ / : * ? " < > |` become `%XX`; a trailing space/`.'`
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

/// Character export file name stem (Java
/// `CharacterTag.getCharacterExportFileName`,
/// `flash/tags/base/CharacterTag.java:139-150`): the id, plus
/// `_exportName` when set, plus `_` + the single class name
/// when exactly one class name is present.
#[must_use]
pub fn character_export_file_name(
    character_id: i32,
    export_name: Option<&str>,
    class_names: &[String],
) -> String {
    let mut result = character_id.to_string();
    if let Some(name) = export_name {
        result.push('_');
        result.push_str(name);
    }
    if class_names.len() == 1 {
        result.push('_');
        result.push_str(&class_names[0]);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{character_export_file_name, make_file_name};

    #[test]
    fn make_file_name_encodes_invalid_chars() {
        // Java: <32 plus \ / : * ? " < > | become %XX (Helper.java:989).
        assert_eq!(make_file_name("a/b:c"), "a%2Fb%3Ac");
        assert_eq!(make_file_name("a\tb"), "a%09b");
        assert_eq!(make_file_name("ok name.png"), "ok name.png");
    }

    #[test]
    fn make_file_name_trailing_and_empty() {
        assert_eq!(make_file_name("name "), "name%20");
        assert_eq!(make_file_name("name."), "name%2E");
        assert_eq!(make_file_name(""), "unnamed");
        assert_eq!(make_file_name("CON"), "_CON");
    }

    #[test]
    fn export_stem_from_id_export_and_class() {
        assert_eq!(character_export_file_name(5, None, &[]), "5");
        assert_eq!(character_export_file_name(5, Some("hero"), &[]), "5_hero");
        assert_eq!(
            character_export_file_name(5, None, &["com.example.Hero".into()]),
            "5_com.example.Hero"
        );
        // Two class names: no class suffix (Java size() == 1 gate).
        assert_eq!(
            character_export_file_name(5, None, &["a.A".into(), "b.B".into()]),
            "5"
        );
    }
}
