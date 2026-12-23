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
//! Documented deferrals: `Configuration.autoDeobfuscateIdentifiers`;
//! `DottedChain.toPrintableString` deobfuscation printing
//! landed with the IdentifiersDeobfuscation slice (6e-93) —
//! export names here stay raw (`getCharacterExportFileName`
//! upstream uses the raw dotted chain).

use crate::graph::dotted_chain::DottedChain;

/// File-name sanitization (defined in `helpers::file_name`, a
/// leaf shared with the dotted-chain file-path form);
/// re-exported here for the existing exporters path.
pub use crate::helpers::file_name::make_file_name;

/// One exported file: sanitized name + payload bytes (Java
/// exporters return `List<File>`; the bytes live in the file).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedFile {
    /// File name inside the export folder (already sanitized).
    pub file_name: String,
    /// File payload.
    pub data: Vec<u8>,
}

/// Character export file name stem (Java
/// `CharacterTag.getCharacterExportFileName`,
/// `flash/tags/base/CharacterTag.java:139-150`): the id, plus
/// `_exportName` when set, plus `_` + the single class name
/// when exactly one class name is present. An empty export
/// name contributes no segment:
/// `SWF.assignExportNamesToSymbols` stores `""` for absent
/// names (SWF.java:2842-2844), and the FFDec 26.6.0 oracle
/// exports single-underscore stems (e.g. Sauce
/// `97_DT_HighlightFilter.bin`, not `97__DT_HighlightFilter.bin`).
#[must_use]
pub fn character_export_file_name(
    character_id: i32,
    export_name: Option<&str>,
    class_names: &[String],
) -> String {
    let mut result = character_id.to_string();
    if let Some(name) = export_name.filter(|name| !name.is_empty()) {
        result.push('_');
        result.push_str(name);
    }
    if class_names.len() == 1 {
        result.push('_');
        // Java `getCharacterExportFileName`
        // (CharacterTag.java:142-150): the class segment
        // is always the printable form
        // (`DottedChain.parseNoSuffix(...).toPrintableString`),
        // so embed stems match the printed class name.
        let chain = DottedChain::parse_no_suffix(Some(&class_names[0]));
        let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
        result.push_str(&chain.to_printable_string(&mut used, None, true));
    }
    result
}
