// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `TextExporter.java`
//! (`flash/exporters/TextExporter.java:52-178`) and
//! `StaticTextTag.getTexts`
//! (`flash/tags/base/StaticTextTag.java:188-209`): the PLAIN
//! text mode (per-record strings joined with the configured
//! record separator, optionally into one file).
//!
//! Documented deferrals: SVG mode (needs the
//! `SVGExporter`/`toSVG` rendering surface)
//! returns [`TextExportError::UnportedMode`];
//! FORMATTED mode lands as
//! [`export_texts_formatted`] over
//! `text_formatted::get_formatted_text` (the
//! richer [`super::text_formatted::FormattedFont`]
//! resolver does not fit the PLAIN code-table
//! callback shape); the two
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
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rect::Rect;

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

    /// Text bounds (Java `StaticTextTag.textBounds`).
    #[must_use]
    pub fn text_bounds(&self) -> &Rect {
        match self {
            Self::DefineText(t) => &t.text_bounds,
            Self::DefineText2(t) => &t.text_bounds,
        }
    }

    /// Text matrix (Java `StaticTextTag.textMatrix`).
    #[must_use]
    pub fn text_matrix(&self) -> &Matrix {
        match self {
            Self::DefineText(t) => &t.text_matrix,
            Self::DefineText2(t) => &t.text_matrix,
        }
    }

    /// Text number (Java `getTextNum`).
    #[must_use]
    pub fn text_num(&self) -> i32 {
        match self {
            Self::DefineText(t) => t.get_text_num(),
            Self::DefineText2(t) => t.get_text_num(),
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

/// Export texts in FORMATTED mode (Java
/// `exportTexts` FORMATTED arms,
/// TextExporter.java:105-178: single-file layout
/// with `ID:` headers and file separators, or
/// one `<stem>.txt` per tag carrying the
/// formatted text verbatim).
pub fn export_texts_formatted(
    tags: &[(String, StaticText<'_>)],
    single_file: bool,
    file_separator: &str,
    mut font: impl FnMut(i32) -> Option<super::text_formatted::FormattedFont>,
) -> Vec<ExportedFile> {
    if single_file {
        let mut out = String::new();
        for (_stem, tag) in tags {
            let _ =
                core::fmt::Write::write_fmt(&mut out, format_args!("ID: {}\n", tag.character_id()));
            out.push_str(&super::text_formatted::get_formatted_text(
                *tag, false, &mut font,
            ));
            let _ = core::fmt::Write::write_fmt(&mut out, format_args!("\n{file_separator}\n"));
        }
        return vec![ExportedFile {
            file_name: TEXT_EXPORT_FILENAME_FORMATTED.to_string(),
            data: out.into_bytes(),
        }];
    }
    tags.iter()
        .map(|(stem, tag)| ExportedFile {
            file_name: make_file_name(&format!("{stem}.txt")),
            data: super::text_formatted::get_formatted_text(*tag, false, &mut font).into_bytes(),
        })
        .collect()
}
