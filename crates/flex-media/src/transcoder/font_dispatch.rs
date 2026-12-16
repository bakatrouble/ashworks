//! Font location resolution + `getDefineFont` loop.
//!
//! Java map: `FontTranscoder.doTranscode`
//! (`modules/compiler/src/java/flex2/compiler/media/FontTranscoder.java:95-193`)
//! builds the location list (`source` URL, `systemFont` name, or
//! `resolveSourceList` entries, `:103-129,310-335`), derives the
//! alias (`fontName` → `systemFont` → `fontFamily`, `:131-144`),
//! validates `flashType`/`advancedAntiAliasing`
//! (`useAdvancedAntiAliasing`, `:341-381`), then
//! `getDefineFont` (`:251-308`) tries each location in order:
//! `InvalidUnicodeRangeException` aborts immediately (`:272-277`),
//! any other failure logs `ExceptionWhileTranscoding` and continues
//! (`:278-299`), and total failure throws `UnableToBuildFont`
//! (`:307`).

use super::dispatch::{EmbedRequest, EmbedTranscodeError};
use crate::font::{
    FontOptions, FontTranscode, find_system_font, parse_unicode_ranges, transcode_font,
};

/// One resolved font location attempt.
enum FontLocation {
    /// Resolved file bytes with the request label (for messages).
    Bytes { label: String, bytes: Vec<u8> },
    /// Installed-family name, resolved per attempt (`systemFont`).
    System(String),
}

/// Successful font transcode plus the per-location failures Java logs
/// before the succeeding location (`FontTranscoder.java:285-298`).
pub(super) struct FontEmbedOutcome {
    pub transcode: FontTranscode,
    pub logged: Vec<String>,
}

fn bad_parameters() -> EmbedTranscodeError {
    EmbedTranscodeError::BadParameters
}

/// `useAdvancedAntiAliasing` validation (`FontTranscoder.java:341-381`):
/// `advancedAntiAliasing` wins over the deprecated `flashType`; a
/// present value that is neither `true` nor `false` (case-insensitive)
/// throws the error named for the argument that supplied it.
pub(crate) fn check_advanced_anti_aliasing(
    advanced: Option<&str>,
    flash_type: Option<&str>,
) -> Result<(), EmbedTranscodeError> {
    let (value, flash_type_as_name) = match (advanced, flash_type) {
        (Some(value), _) => (Some(value), false),
        (None, Some(value)) => (Some(value), true),
        (None, None) => (None, true),
    };
    let Some(value) = value else {
        return Ok(());
    };
    if value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("false") {
        return Ok(());
    }
    Err(if flash_type_as_name {
        EmbedTranscodeError::BadFlashType
    } else {
        EmbedTranscodeError::BadAdvancedAntiAliasing
    })
}

/// `FontTranscoder.doTranscode` font arm (`FontTranscoder.java:95-193`).
pub(super) fn transcode_font_embed(
    req: &EmbedRequest,
    resolve: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<FontEmbedOutcome, EmbedTranscodeError> {
    let has_source = req.source.is_some();
    let system_font = req.arg("systemFont").map(str::to_string);
    let source_list = req.arg("sourceList").map(str::to_string);
    // Exactly one of source/systemFont/sourceList (`:103-129`).
    let locations = if has_source {
        if system_font.is_some() || source_list.is_some() {
            return Err(bad_parameters());
        }
        let source = req.source.clone().unwrap_or_default();
        let bytes = resolve(&source).ok_or_else(|| EmbedTranscodeError::UnableToResolve {
            path: source.clone(),
        })?;
        vec![FontLocation::Bytes {
            label: source,
            bytes,
        }]
    } else if let Some(name) = &system_font {
        if source_list.is_some() {
            return Err(bad_parameters());
        }
        vec![FontLocation::System(name.clone())]
    } else if let Some(list) = &source_list {
        resolve_source_list(list, resolve)?
    } else {
        return Err(bad_parameters());
    };
    // Alias chain `fontName` → `systemFont` → `fontFamily` (`:131-144`).
    let alias = req
        .arg("fontName")
        .map(str::to_string)
        .or_else(|| system_font.clone())
        .or_else(|| req.arg("fontFamily").map(str::to_string))
        .ok_or_else(bad_parameters)?;
    check_advanced_anti_aliasing(req.arg("advancedAntiAliasing"), req.arg("flashType"))?;
    // Range validation aborts the loop on the first attempt
    // (`:272-277`); validating up front is observationally equal
    // because no location succeeds before the manager parses ranges.
    if let Some(spec) = req.arg("unicodeRange")
        && let Err(message) = parse_unicode_ranges(spec)
    {
        let range = message
            .strip_prefix("invalid unicodeRange: ")
            .unwrap_or(&message)
            .to_string();
        return Err(EmbedTranscodeError::InvalidUnicodeRange { range });
    }
    let bold = req
        .arg("fontWeight")
        .is_some_and(|v| crate::embed_check::is_bold(Some(v)));
    let italic = req
        .arg("fontStyle")
        .is_some_and(|v| crate::embed_check::is_italic(Some(v)));
    let declared_style = (req.arg("fontWeight").is_some() || req.arg("fontStyle").is_some())
        .then_some((bold, italic));
    let opts = FontOptions {
        face_index: 0,
        unicode_range: req.arg("unicodeRange").map(str::to_string),
        full_charset: req.arg("unicodeRange").is_none(),
        // Java always requests `stagDefineFont3` (`:255`).
        define_font3: true,
        declared_style,
    };
    let mut logged = Vec::new();
    for location in &locations {
        let (bytes, label) = match location {
            FontLocation::Bytes { label, bytes } => (bytes.clone(), label.clone()),
            FontLocation::System(name) => {
                if let Some(hit) = find_system_font(name, bold, italic) {
                    (hit.bytes, name.clone())
                } else {
                    logged.push(
                        EmbedTranscodeError::ExceptionWhileTranscoding {
                            message: system_font_not_found(&alias, name, bold, italic),
                        }
                        .to_string(),
                    );
                    continue;
                }
            }
        };
        match transcode_font(&bytes, &opts, &[]) {
            Ok(transcode) => return Ok(FontEmbedOutcome { transcode, logged }),
            Err(_) => {
                logged.push(
                    EmbedTranscodeError::ExceptionWhileTranscoding {
                        message: format!(
                            "Unexpected exception encountered while reading font file '{label}'"
                        ),
                    }
                    .to_string(),
                );
            }
        }
    }
    Err(EmbedTranscodeError::UnableToBuildFont { font_name: alias })
}

/// Manager lookup failure for a `systemFont` location (the
/// `ExceptionWhileTranscoding` payload the loop logs, `:285-298`).
fn system_font_not_found(alias: &str, family: &str, bold: bool, italic: bool) -> String {
    let weight = match (bold, italic) {
        (true, true) => "bold weight and italic style",
        (true, false) => "bold weight",
        (false, true) => "italic style",
        (false, false) => "plain weight and style",
    };
    format!("Font for alias '{alias}' with {weight} was not found by family name '{family}'")
}

/// `resolveSourceList` (`FontTranscoder.java:310-335`): `local(…)`
/// entries are system locations (`LocalSource`), `url(…)`/bare
/// entries resolve through the context (`URLSource`); an
/// unresolvable URL entry aborts with `UnableToResolve`
/// (`AbstractTranscoder.java:156-172`), before the location loop.
fn resolve_source_list(
    list: &str,
    resolve: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Vec<FontLocation>, EmbedTranscodeError> {
    let mut locations = Vec::new();
    for entry in split_list_entries(list) {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let (kind, inner) = unwrap_css_fn(entry);
        let inner = inner.trim().trim_matches(['\'', '"']);
        if kind == Some("local") {
            locations.push(FontLocation::System(inner.to_string()));
        } else {
            let path = if kind == Some("url") {
                inner
            } else {
                entry.trim_matches(['\'', '"'])
            };
            let bytes = resolve(path).ok_or_else(|| EmbedTranscodeError::UnableToResolve {
                path: path.to_string(),
            })?;
            locations.push(FontLocation::Bytes {
                label: path.to_string(),
                bytes,
            });
        }
    }
    Ok(locations)
}

/// Split a CSS `src:`-style list on top-level commas (commas inside
/// `local(…)`/`url(…)` or quotes do not separate).
pub(crate) fn split_list_entries(value: &str) -> Vec<String> {
    let mut entries = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for ch in value.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '(' => depth += 1,
            None if ch == ')' => depth = (depth - 1).max(0),
            None if ch == ',' && depth == 0 => {
                entries.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(ch);
    }
    entries.push(current);
    entries
}

/// `local(…)`/`url(…)` wrapper split.
fn unwrap_css_fn(entry: &str) -> (Option<&str>, &str) {
    for name in ["local", "url"] {
        if let Some(rest) = entry.strip_prefix(name)
            && let Some(inner) = rest
                .trim()
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
        {
            return (Some(name), inner);
        }
    }
    (None, entry)
}
