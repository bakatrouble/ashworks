//! `@font-face` validation.

use super::{CheckLevel, CssCheck, CssDiag};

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
pub(crate) fn check_font_face(
    out: &mut CssCheck,
    decls: &[(i32, String, String)],
    is_document: bool,
) {
    let _ = is_document;
    let mut family: Option<(&str, i32)> = None;
    let mut has_source = false;
    let mut bold = false;
    let mut italic = false;
    for (line, name, value) in decls {
        if name.eq_ignore_ascii_case("fontFamily") || name.eq_ignore_ascii_case("font-family") {
            family = Some((value.as_str(), *line));
        } else if is_font_source(name, value) {
            has_source = true;
        } else if name.eq_ignore_ascii_case("fontWeight") && value.eq_ignore_ascii_case("bold") {
            bold = true;
        } else if name.eq_ignore_ascii_case("fontStyle") && value.eq_ignore_ascii_case("italic") {
            italic = true;
        }
    }
    let Some((alias_raw, line)) = family else {
        return;
    };
    if has_source {
        return;
    }
    let alias = alias_raw
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .to_string();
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
