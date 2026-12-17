// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `SymbolClassExporter.java`
//! (`flash/exporters/SymbolClassExporter.java:46-93`): writes
//! `symbols.csv` with one `<id>;"<escaped name>"` line per
//! `ExportAssets`/`SymbolClass` entry, in tag order. Returns
//! `None` when no such tags exist (Java returns an empty list
//! without writing). Java's `Helper.newLine` is the platform
//! line separator; this port uses `\n` (the crate targets
//! behavior, and the separator config is not ported).

use crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string;
use crate::flash::tags::export_assets_tag::ExportAssetsTag;
use crate::flash::tags::symbol_class_tag::SymbolClassTag;

use super::exported_file::ExportedFile;

/// Export file name (Java `SYMBOL_CLASS_EXPORT_FILENAME`).
pub const SYMBOL_CLASS_EXPORT_FILENAME: &str = "symbols.csv";

/// One symbol-class source tag (Java `instanceof` dispatch).
#[derive(Debug, Clone, Copy)]
pub enum SymbolClassSource<'a> {
    /// `ExportAssets` tag.
    ExportAssets(&'a ExportAssetsTag),
    /// `SymbolClass` tag.
    SymbolClass(&'a SymbolClassTag),
}

impl SymbolClassSource<'_> {
    /// Character ids (Java `tags`).
    fn ids(&self) -> &[i32] {
        match self {
            Self::ExportAssets(t) => &t.tags,
            Self::SymbolClass(t) => &t.tags,
        }
    }

    /// Names (Java `names`).
    fn names(&self) -> &[String] {
        match self {
            Self::ExportAssets(t) => &t.names,
            Self::SymbolClass(t) => &t.names,
        }
    }
}

/// Render `symbols.csv` (Java `exportNames` core,
/// `SymbolClassExporter.java:66-84`): each line is
/// `<id>;"` + `escapePCodeString(name)` with `"` doubled +
/// `"` + newline. `None` for an empty tag list.
#[must_use]
pub fn export_symbol_class_csv(sources: &[SymbolClassSource<'_>]) -> Option<ExportedFile> {
    if sources.is_empty() {
        return None;
    }
    let mut out = String::new();
    for src in sources {
        for (id, name) in src.ids().iter().zip(src.names()) {
            let escaped = escape_pcode_string(name).replace('"', "\"\"");
            let _ = core::fmt::Write::write_fmt(&mut out, format_args!("{id};\"{escaped}\"\n"));
        }
    }
    Some(ExportedFile {
        file_name: SYMBOL_CLASS_EXPORT_FILENAME.to_string(),
        data: out.into_bytes(),
    })
}

#[cfg(test)]
mod tests {
    use super::{SYMBOL_CLASS_EXPORT_FILENAME, SymbolClassSource, export_symbol_class_csv};
    use crate::flash::tags::export_assets_tag::ExportAssetsTag;
    use crate::flash::tags::symbol_class_tag::SymbolClassTag;

    #[test]
    fn empty_sources_write_nothing() {
        assert!(export_symbol_class_csv(&[]).is_none());
    }

    #[test]
    fn lines_follow_tag_order_and_escape_quotes() {
        let mut ea = ExportAssetsTag::new();
        ea.tags = vec![3];
        ea.names = vec!["hero".into()];
        let mut sc = SymbolClassTag::new();
        sc.tags = vec![9];
        sc.names = vec!["com.example.\"Odd\"".into()];
        let out = export_symbol_class_csv(&[
            SymbolClassSource::ExportAssets(&ea),
            SymbolClassSource::SymbolClass(&sc),
        ])
        .expect("csv");
        assert_eq!(out.file_name, SYMBOL_CLASS_EXPORT_FILENAME);
        let text = String::from_utf8(out.data).expect("utf8");
        assert!(text.starts_with("3;\"hero\"\n"), "got {text:?}");
        assert!(text.contains("9;\""), "got {text:?}");
    }
}
