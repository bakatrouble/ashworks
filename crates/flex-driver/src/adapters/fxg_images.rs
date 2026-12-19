//! FXG beside-file image capture for `BitmapFill`/`BitmapImage`
//! sources (Java `parseSource`), read at parse1.

use crate::Source;

/// Images the document names through `source="…"` attributes
/// (bitmap fill/image sources): Java `parseSource`
/// (`FXG2SWFTranscoder.java:1494-1518`) accepts `@Embed('…')` and raw
/// relative paths alike; both resolve beside the FXG file.
pub(super) fn bitmap_images(text: &str, source: &Source) -> Vec<crate::UnitImage> {
    let Some(dir) = source
        .file_path
        .as_deref()
        .and_then(std::path::Path::parent)
    else {
        return Vec::new();
    };
    let mut images: Vec<crate::UnitImage> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("source=") {
        let tail = rest[at + "source=".len()..].trim_start();
        let Some(quote) = tail.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            rest = tail;
            continue;
        };
        let Some(end) = tail[1..].find(quote) else {
            break;
        };
        let raw = &tail[1..=end];
        rest = &tail[1 + end..];
        let Some(key) = parse_source_key(raw) else {
            continue;
        };
        if images
            .iter()
            .any(|image| image.source == std::path::Path::new(&key))
        {
            continue;
        }
        if let Ok(bytes) = std::fs::read(dir.join(&key)) {
            images.push(crate::UnitImage {
                source: std::path::PathBuf::from(key),
                bytes,
            });
        }
    }
    images
}

/// Java `parseSource` normalization for a raw `source` attribute value
/// (mirrors `flex_media`'s emitter-side key; the `=` split covers the
/// `@Embed(source='…')` spelling).
fn parse_source_key(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("@Embed(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let inner = inner.rsplit_once('=').map_or(inner, |(_, value)| value);
        let key = inner.trim().trim_matches(['\'', '"']);
        return (!key.is_empty()).then(|| key.to_string());
    }
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}
