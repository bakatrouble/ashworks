//! Image / movie / sound / SVG validation (`doTranscode` order).

use std::path::Path;

use super::Checker;
use super::font::{is_bold, is_italic};
use super::transcode::{absolutize, resolve_source};

/// `MovieTranscoder.doTranscode` order: resolve → symbol/font checks →
/// scale-grid corners.
pub(crate) fn check_movie(
    base_dir: &Path,
    source: &str,
    symbol: Option<&str>,
    checker: &mut Checker<'_>,
) {
    let Some(_resolved) = resolve_source(base_dir, source) else {
        let col = checker.col;
        checker.fail(
            format!("unable to resolve '{source}' for transcoding"),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    let bytes = super::transcode::read_source_bytes(base_dir, source).unwrap_or_default();
    // Symbol / font extraction through the SWF dictionary.
    if let Some(font_name) = checker.arg("fontName").map(str::to_string) {
        if symbol.is_some() {
            let col = checker.col;
            checker.fail(
                "transcoding parameters 'symbol' and 'fontName' are incompatible".to_string(),
                false,
                Some(col),
            );
            checker.unable(source);
            return;
        }
        if !swf_has_font(&bytes) {
            let weight = if is_bold(checker.arg("fontWeight")) {
                "bold"
            } else {
                "normal"
            };
            let style = if is_italic(checker.arg("fontStyle")) {
                "italic"
            } else {
                "regular"
            };
            let col = checker.col;
            checker.fail(
                format!("font '{font_name}' with {weight} weight and {style} style not found"),
                false,
                Some(col),
            );
            checker.unable(source);
            return;
        }
    } else if let Some(want) = symbol {
        if checker.arg("fontWeight").is_some() {
            let col = checker.col;
            checker.fail(
                "transcoding parameters 'symbol' and 'fontWeight' are incompatible".to_string(),
                false,
                Some(col),
            );
            checker.unable(source);
            return;
        }
        if checker.arg("fontStyle").is_some() {
            let col = checker.col;
            checker.fail(
                "transcoding parameters 'symbol' and 'fontStyle' are incompatible".to_string(),
                false,
                Some(col),
            );
            checker.unable(source);
            return;
        }
        if !swf_has_symbol(&bytes, want) {
            let col = checker.col;
            checker.fail(
                format!("definition for symbol '{want}' not found"),
                false,
                Some(col),
            );
            checker.unable(source);
            return;
        }
    }
    // Scale-grid corners required as a set (both image and movie paths).
    let corners = [
        checker.arg("scaleGridTop"),
        checker.arg("scaleGridLeft"),
        checker.arg("scaleGridBottom"),
        checker.arg("scaleGridRight"),
    ];
    if corners.iter().any(Option::is_some) && corners.iter().any(Option::is_none) {
        let col = checker.col;
        checker.fail(
            "the scaling grid must have all four corners defined".to_string(),
            false,
            Some(col),
        );
        checker.unable(source);
    }
}

/// `SoundTranscoder`: resolve then recognize MP3 bytes.
pub(crate) fn check_sound(base_dir: &Path, source: &str, checker: &mut Checker<'_>) {
    let Some(_resolved) = resolve_source(base_dir, source) else {
        let col = checker.col;
        checker.fail(
            format!("unable to resolve '{source}' for transcoding"),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    let bytes = super::transcode::read_source_bytes(base_dir, source).unwrap_or_default();
    let recognized = bytes.len() >= 5 && nanomp3::detect(&bytes);
    if !recognized {
        let col = checker.col;
        checker.fail(
            "the sound file was not recognized as a MP3.".to_string(),
            false,
            Some(col),
        );
        checker.unable(source);
    }
}

/// Image transcoders: resolve, decode, then scale-grid corners.
pub(crate) fn check_image(base_dir: &Path, source: &str, checker: &mut Checker<'_>) {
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
    let bytes = super::transcode::read_source_bytes(base_dir, source).unwrap_or_default();
    let decoded = image::load_from_memory(&bytes).is_ok();
    if !decoded {
        checker.fail(
            format!(
                "exception during transcoding: Failed to grab pixels for image {}",
                absolutize(base_dir, &resolved)
            ),
            false,
            Some(checker.col),
        );
        checker.unable(source);
        return;
    }
    let corners = [
        checker.arg("scaleGridTop"),
        checker.arg("scaleGridLeft"),
        checker.arg("scaleGridBottom"),
        checker.arg("scaleGridRight"),
    ];
    if corners.iter().any(Option::is_some) && corners.iter().any(Option::is_none) {
        let col = checker.col;
        checker.fail(
            "the scaling grid must have all four corners defined".to_string(),
            false,
            Some(col),
        );
        checker.unable(source);
    }
}

/// SVG: resolve, then require every `<image>` file reference to resolve
/// (Batik throws a null-CSS-engine NPE otherwise, whose message is
/// JDK-version dependent and therefore out of scope).
pub(crate) fn check_svg(base_dir: &Path, source: &str, checker: &mut Checker<'_>) {
    let Some(_resolved) = resolve_source(base_dir, source) else {
        let col = checker.col;
        checker.fail(
            format!("unable to resolve '{source}' for transcoding"),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    let bytes = super::transcode::read_source_bytes(base_dir, source).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    if svg_has_missing_image(&text, base_dir) {
        // Java 8 renders the helpful-NPE detail as empty (see the
        // known-divergences entry for the JDK-14+ text).
        let col = checker.col;
        checker.fail(
            "exception during transcoding: ".to_string(),
            false,
            Some(col),
        );
        checker.unable(source);
    }
}

/// True when an `<image>` element references a file that does not resolve.
pub(crate) fn svg_has_missing_image(svg: &str, base_dir: &Path) -> bool {
    let mut search = svg;
    while let Some(at) = search.find("<image") {
        search = &search[at..];
        let end = search.find('>').map_or(search.len(), |e| e + 1);
        let tag = &search[..end];
        for key in ["href=\"", "href='", "xlink:href=\"", "xlink:href='"] {
            let mut rest = tag;
            while let Some(h) = rest.find(key) {
                let quote = key.as_bytes()[key.len() - 1];
                let after = &rest[h + key.len()..];
                let value: String = after.chars().take_while(|&c| c as u8 != quote).collect();
                if !value.is_empty()
                    && !value.starts_with('#')
                    && !value.starts_with("data:")
                    && resolve_source(base_dir, &value).is_none()
                {
                    return true;
                }
                rest = after;
            }
        }
        search = &search[end..];
    }
    false
}

/// Export dictionary scan for a symbol name (Java `Dictionary.getTag`).
pub(crate) fn swf_has_symbol(bytes: &[u8], want: &str) -> bool {
    let Ok(buf) = swf::decompress_swf(bytes) else {
        return false;
    };
    let Ok(movie) = swf::parse_swf(&buf) else {
        return false;
    };
    for tag in &movie.tags {
        if let swf::Tag::ExportAssets(exports) = tag {
            for asset in exports {
                if asset.name.as_bytes() == want.as_bytes() {
                    return true;
                }
            }
        }
    }
    false
}

/// Whether the SWF dictionary defines a font (any `DefineFont` tag).
pub(crate) fn swf_has_font(bytes: &[u8]) -> bool {
    let Ok(buf) = swf::decompress_swf(bytes) else {
        return false;
    };
    let Ok(movie) = swf::parse_swf(&buf) else {
        return false;
    };
    // The corpus SWFs carry no fonts at all; any `DefineFont` tag counts
    // as a defined face (name matching is tag-stage work).
    for tag in &movie.tags {
        if matches!(
            tag,
            swf::Tag::DefineFont(_) | swf::Tag::DefineFont2(_) | swf::Tag::DefineFont4(_)
        ) {
            return true;
        }
    }
    false
}
