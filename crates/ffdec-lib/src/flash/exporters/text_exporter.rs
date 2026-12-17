// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `TextExporter.java`
//! (`flash/exporters/TextExporter.java:52-178`) and
//! `StaticTextTag.getTexts`
//! (`flash/tags/base/StaticTextTag.java:188-209`): the PLAIN
//! text mode (per-record strings joined with the configured
//! record separator, optionally into one file).
//!
//! Documented deferrals: FORMATTED mode
//! (`getFormattedText` highlighted-span rendering,
//! `StaticTextTag.java:275+`) and SVG mode (needs the
//! `SVGExporter`/`toSVG` rendering surface) return
//! [`TextExportError::UnportedMode`]; the two
//! `Configuration` separator strings are parameters (the
//! configuration classes are app-level, not ported);
//! ShiftJIS/ANSI code-table charset conversion
//! (`Utf8Helper.codePointToChar`, `DefineFont2Tag.java:432`)
//! uses the raw code point. `Helper.newLine` (platform
//! separator) ports as `\n`.

use crate::flash::tags::define_text_tag::DefineTextTag;
use crate::flash::tags::define_text2_tag::DefineText2Tag;
use crate::flash::types::text_record::TextRecord;

use super::exported_file::{ExportedFile, make_file_name};
use super::modes::text_export_mode::TextExportMode;

/// Formatted single-file name (Java
/// `TEXT_EXPORT_FILENAME_FORMATTED`).
pub const TEXT_EXPORT_FILENAME_FORMATTED: &str = "textsformatted.txt";
/// Plain single-file name (Java `TEXT_EXPORT_FILENAME_PLAIN`).
pub const TEXT_EXPORT_FILENAME_PLAIN: &str = "textsplain.txt";

/// Failure modes of [`export_texts`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TextExportError {
    /// FORMATTED/SVG modes are not ported yet.
    #[error("text export mode {0} is not ported")]
    UnportedMode(String),
}

/// A static text tag with its records (Java `TextTag`
/// surface used by `getTexts`).
#[derive(Debug, Clone, Copy)]
pub enum StaticText<'a> {
    /// `DefineText` (text group 1).
    DefineText(&'a DefineTextTag),
    /// `DefineText2` (text group 2).
    DefineText2(&'a DefineText2Tag),
}

impl StaticText<'_> {
    /// Character id.
    #[must_use]
    pub fn character_id(&self) -> i32 {
        match self {
            Self::DefineText(t) => t.character_id,
            Self::DefineText2(t) => t.character_id,
        }
    }

    /// Text records.
    #[must_use]
    pub fn text_records(&self) -> &[TextRecord] {
        match self {
            Self::DefineText(t) => &t.text_records,
            Self::DefineText2(t) => &t.text_records,
        }
    }
}

/// Record text (Java `TEXTRECORD.getText` +
/// `FontTag.glyphToChar`, `TEXTRECORD.java:107-113`): map each
/// glyph index through the font code table. Out-of-range
/// indices yield U+FFFD stand-ins (Java throws; the exporter
/// path never exercised that).
#[must_use]
pub fn record_text(record: &TextRecord, code_table: &[i32]) -> String {
    let mut out = String::new();
    for entry in &record.glyph_entries {
        let idx = entry.glyph_index;
        let ch = match usize::try_from(idx).ok().and_then(|i| code_table.get(i)) {
            Some(&cp) => char::from_u32(u32::try_from(cp).unwrap_or(0)).unwrap_or('\u{FFFD}'),
            None => '\u{FFFD}',
        };
        out.push(ch);
    }
    out
}

/// Per-record texts for one text tag (Java
/// `StaticTextTag.getTexts`, lines 188-209): the current font
/// persists across records; a record with no resolvable font
/// yields the `fontNotFound` line (`AppResources.properties:34`).
/// `font_code_table` resolves a font id to its code table.
#[must_use]
pub fn get_texts(
    records: &[TextRecord],
    mut font_code_table: impl FnMut(i32) -> Option<Vec<i32>>,
) -> Vec<String> {
    let mut current: Option<Vec<i32>> = None;
    let mut ret = Vec::new();
    for record in records {
        if record.style_flags_has_font
            && let Some(table) = font_code_table(record.font_id)
        {
            current = Some(table);
        }
        match &current {
            Some(table) => ret.push(record_text(record, table)),
            None => ret.push(format!("Font with id={} was not found.", record.font_id)),
        }
    }
    ret
}

/// Export texts in PLAIN mode (Java `exportTexts` PLAIN arms,
/// `TextExporter.java:105-178`): `single_file` joins every
/// tag's records into one file (`ID: <id>` headers, records
/// joined by `"\n" + record_separator + "\n"`, tags separated
/// by `"\n" + file_separator + "\n"`); otherwise one
/// `<id>.txt` per tag. The stem carries no export-name suffix
/// here because Java uses `getCharacterExportFileName()`;
/// callers pass the already-built stems via `stems`.
pub fn export_texts(
    tags: &[(String, StaticText<'_>)],
    mode: TextExportMode,
    single_file: bool,
    record_separator: &str,
    file_separator: &str,
    mut font_code_table: impl FnMut(i32) -> Option<Vec<i32>>,
) -> Result<Vec<ExportedFile>, TextExportError> {
    if mode != TextExportMode::Plain {
        return Err(TextExportError::UnportedMode(mode.to_string()));
    }
    let joined_records = |texts: &[String]| -> String {
        let sep = format!("\n{record_separator}\n");
        texts.join(&sep)
    };
    if single_file {
        let mut out = String::new();
        for (stem, tag) in tags {
            let _ = stem;
            let _ =
                core::fmt::Write::write_fmt(&mut out, format_args!("ID: {}\n", tag.character_id()));
            let texts = get_texts(tag.text_records(), &mut font_code_table);
            out.push_str(&joined_records(&texts));
            let _ = core::fmt::Write::write_fmt(&mut out, format_args!("\n{file_separator}\n"));
        }
        return Ok(vec![ExportedFile {
            file_name: TEXT_EXPORT_FILENAME_PLAIN.to_string(),
            data: out.into_bytes(),
        }]);
    }
    let mut ret = Vec::new();
    for (stem, tag) in tags {
        let texts = get_texts(tag.text_records(), &mut font_code_table);
        ret.push(ExportedFile {
            file_name: make_file_name(&format!("{stem}.txt")),
            data: joined_records(&texts).into_bytes(),
        });
    }
    Ok(ret)
}

#[cfg(test)]
mod tests {
    use super::{StaticText, export_texts, get_texts, record_text};
    use crate::flash::exporters::modes::text_export_mode::TextExportMode;
    use crate::flash::tags::define_text_tag::DefineTextTag;
    use crate::flash::types::glyph_entry::GlyphEntry;
    use crate::flash::types::text_record::TextRecord;

    fn record(font: bool, font_id: i32, glyphs: &[i32]) -> TextRecord {
        TextRecord {
            style_flags_has_font: font,
            font_id,
            glyph_entries: glyphs
                .iter()
                .map(|&g| GlyphEntry {
                    glyph_index: g,
                    glyph_advance: 0,
                })
                .collect(),
            ..TextRecord::default()
        }
    }

    #[test]
    fn record_text_maps_through_code_table() {
        let r = record(true, 1, &[0, 1, 2]);
        assert_eq!(record_text(&r, &[72, 105, 33]), "Hi!");
    }

    #[test]
    fn font_persists_across_records_and_missing_font_reports() {
        let records = vec![record(true, 1, &[0]), record(false, 1, &[1])];
        let texts = get_texts(
            &records,
            |id| {
                if id == 1 { Some(vec![65, 66]) } else { None }
            },
        );
        assert_eq!(texts, vec!["A".to_string(), "B".to_string()]);

        let texts = get_texts(&[record(true, 42, &[0])], |_| None);
        assert_eq!(texts, vec!["Font with id=42 was not found.".to_string()]);
    }

    #[test]
    fn plain_single_file_layout() {
        let mut t = DefineTextTag::new();
        t.character_id = 4;
        t.text_records = vec![record(true, 1, &[0, 1])];
        let out = export_texts(
            &[("4".to_string(), StaticText::DefineText(&t))],
            TextExportMode::Plain,
            true,
            "---",
            "===",
            |_| Some(vec![72, 105]),
        )
        .expect("plain");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].file_name, "textsplain.txt");
        assert_eq!(
            String::from_utf8(out[0].data.clone()).expect("utf8"),
            "ID: 4\nHi\n===\n"
        );
    }

    #[test]
    fn formatted_mode_is_named_unported() {
        let err = export_texts(&[], TextExportMode::Formatted, false, "", "", |_| None);
        assert!(err.is_err());
    }
}
