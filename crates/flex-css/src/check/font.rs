//! `@font-face` validation.

use super::{CheckLevel, CssCheck, CssDiag};
use crate::atrules::{font_face_rule_is_bold, font_face_rule_is_italic};

/// Descriptor names that count as an `@font-face` source.
pub(crate) fn is_font_source(name: &str, value: &str) -> bool {
    if !name.eq_ignore_ascii_case("src") {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    lower.contains("url(") || lower.contains("local(")
}

/// Validate one `@font-face` block's descriptors for the missing-source
/// errors (`FontTranscoder` with a synthesized `systemFont == alias`).
/// A multi-entry `src:` list is rejected with one clean diagnostic.
/// `stem` (the document class stem) no longer appears in any message.
pub(crate) fn check_font_face(
    out: &mut CssCheck,
    decls: &[(i32, String, String)],
    is_document: bool,
    _stem: &str,
) {
    let _ = is_document;
    let mut family: Option<(&str, i32)> = None;
    let mut has_source = false;
    let mut bold = false;
    let mut italic = false;
    let mut src_decl: Option<(i32, &str)> = None;
    for (line, name, value) in decls {
        if name.eq_ignore_ascii_case("fontFamily") || name.eq_ignore_ascii_case("font-family") {
            family = Some((value.as_str(), *line));
        } else if is_font_source(name, value) {
            has_source = true;
            if src_decl.is_none() {
                src_decl = Some((*line, value.as_str()));
            }
        } else if name.eq_ignore_ascii_case("fontWeight") && font_face_rule_is_bold(value) {
            bold = true;
        } else if name.eq_ignore_ascii_case("fontStyle") && font_face_rule_is_italic(value) {
            italic = true;
        }
    }
    let Some((alias_raw, line)) = family else {
        return;
    };
    let alias = alias_raw
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .to_string();
    if let Some((src_line, src_value)) = src_decl
        && count_src_entries(src_value) > 1
    {
        out.diags.push(CssDiag {
            line: src_line,
            level: CheckLevel::Error,
            sac: false,
            message: "multiple @font-face sources are not supported".to_string(),
        });
        return;
    }
    if has_source {
        return;
    }
    // Synthesized `systemFont == alias`: the shadow warning plus the two
    // transcoder errors, all at the `fontFamily` line.
    out.diags.push(CssDiag {
        line,
        level: CheckLevel::Warning,
        sac: false,
        message: format!(
            "the embedded font '{alias}' may shadow a device font of the same name.  \
             Use fontName to alias the font to a different name"
        ),
    });
    let weight = match (bold, italic) {
        (true, true) => "bold weight and italic style",
        (true, false) => "bold weight",
        (false, true) => "italic style",
        (false, false) => "plain weight and style",
    };
    out.diags.push(CssDiag {
        line,
        level: CheckLevel::Error,
        sac: false,
        message: format!(
            "exception during transcoding: Font for alias '{alias}' with {weight} \
             was not found by family name '{alias}'"
        ),
    });
    out.diags.push(CssDiag {
        line,
        level: CheckLevel::Error,
        sac: false,
        message: format!("unable to build font '{alias}'"),
    });
}

/// Count top-level comma-separated entries in an `@font-face src:` value
/// (commas inside `local(…)`/`url(…)` or quotes do not separate).
fn count_src_entries(value: &str) -> usize {
    let mut entries = 1usize;
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for ch in value.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '(' => depth += 1,
            None if ch == ')' => depth = (depth - 1).max(0),
            None if ch == ',' && depth == 0 => entries += 1,
            _ => {}
        }
    }
    entries
}
