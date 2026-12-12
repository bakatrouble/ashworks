//! Font-asset validation (`FontTranscoder` order).

use std::path::Path;

use super::Checker;
use super::transcode::{absolutize, resolve_source};

/// Java `FontTranscoder.isBold` / `isItalic` (trimmed, lowercase prefix).
pub(crate) fn is_bold(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim().to_ascii_lowercase().starts_with("bold"))
}

pub(crate) fn is_italic(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim().to_ascii_lowercase().starts_with("italic"))
}

/// Validate a unicode range spec the way `FontManager.getUnicodeRanges`
/// does, returning the offending uppercased element on failure.
pub(crate) fn check_unicode_range(spec: &str) -> Option<String> {
    let cleaned: String = spec
        .chars()
        .map(|c| match c {
            ';' | '\n' | '\r' | '\u{000C}' => ' ',
            c => c,
        })
        .collect();
    for element in cleaned.split(',') {
        let element = element.trim().to_ascii_uppercase();
        if element.is_empty() {
            continue;
        }
        let Some(range) = element.strip_prefix("U+") else {
            return Some(element);
        };
        let range = range.trim();
        let (low, high) = if range.find('?').is_some_and(|at| at > 0) {
            if range.contains('-') {
                return Some(element);
            }
            (range.replace('?', "0"), range.replace('?', "F"))
        } else if let Some(dash) = range.find('-') {
            if dash == 0 {
                return Some(element);
            }
            let low = range[..dash].trim().to_string();
            let mut high = range[dash + 1..].trim().to_string();
            if let Some(stripped) = high.strip_prefix("U+") {
                high = stripped.trim().to_string();
            }
            (low, high)
        } else if range.len() <= 8 {
            (range.to_string(), range.to_string())
        } else {
            return Some(element);
        };
        let parse_hex = |s: &str| u32::from_str_radix(s.trim(), 16).ok();
        if parse_hex(&low).is_none() {
            return Some(element);
        }
        if parse_hex(&high).is_none() {
            return Some(element);
        }
    }
    None
}

/// `FontTranscoder.doTranscode` order: params → resolve → alias → ranges →
/// font bytes.
pub(crate) fn check_font(base_dir: &Path, source: &str, checker: &mut Checker<'_>) {
    if checker.arg("source").is_some()
        && (checker.arg("systemFont").is_some() || checker.arg("sourceList").is_some())
    {
        let col = checker.col;
        checker.fail(
            "font transcoding requires you to specify 'fontName' and one of 'source', 'systemFont', or 'sourceList'".to_string(),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    }
    let Some(resolved) = resolve_source(base_dir, source) else {
        let col = checker.col;
        checker.fail(
            format!("unable to resolve '{source}' for transcoding"),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    let alias = checker
        .arg("fontName")
        .or_else(|| checker.arg("fontFamily"))
        .map(str::to_string);
    let Some(alias) = alias else {
        let col = checker.col;
        checker.fail(
            "font transcoding requires you to specify 'fontName' and one of 'source', 'systemFont', or 'sourceList'".to_string(),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    if let Some(ranges) = checker.arg("unicodeRange").map(str::to_string)
        && let Some(bad) = check_unicode_range(&ranges)
    {
        let col = checker.col;
        checker.fail(format!("invalid Unicode range '{bad}'"), false, Some(col));
        checker.unable(source);
        return;
    }
    let bytes = super::transcode::read_source_bytes(base_dir, source).unwrap_or_default();
    if ttf_parser::Face::parse(&bytes, 0).is_err() {
        checker.fail(
            format!(
                "exception during transcoding: Unexpected exception encountered while reading font file '{}'",
                absolutize(base_dir, &resolved)
            ),
            false,
            None,
        );
        let col = checker.col;
        checker.fail(format!("unable to build font '{alias}'"), false, Some(col));
        checker.unable(source);
    }
}
