//! SVG `[Embed]` fault selection: Java surfaces the first fault in
//! document order (bridge build before paint).

use std::path::Path;

use super::transcode::resolve_source;

/// First Java-shaped SVG transcode fault message, if any.
pub(crate) fn svg_fault_message(
    decompressed: &[u8],
    text: &str,
    base_dir: &Path,
    abs: &str,
) -> Option<String> {
    // Java surfaces the first fault in document order (bridge build
    // before paint): unresolved clip/mask references, missing images,
    // and rendered masks compete by source position.
    let missing_pos = svg_missing_image_pos(text, base_dir);
    let ids = crate::svg::defined_ids(decompressed);
    let mut fault: Option<(usize, String)> = None;
    let mut consider = |pos: usize, message: String| {
        if fault.as_ref().is_none_or(|(p, _)| pos < *p) {
            fault = Some((pos, message));
        }
    };
    if let Some(pos) = missing_pos {
        // Batik dies with a helpful-NPE inside `getCSSEngine()` when an
        // `<image>` href cannot be loaded (`imgDocument` null); the
        // transcoder wraps that JVM message verbatim.
        consider(
            pos,
            format!(
                "exception during transcoding: {}",
                crate::svg::IMG_DOCUMENT_NULL
            ),
        );
    }
    if let Some(pos) = svg_webp_image_pos(text, base_dir) {
        // A resolvable WebP href hits the same null `imgDocument`:
        // Java's ImageIO path had no WebP decoder (probed exit 2).
        consider(
            pos,
            format!(
                "exception during transcoding: {}",
                crate::svg::IMG_DOCUMENT_NULL
            ),
        );
    }
    for (pos, id, tag, kind) in crate::svg::clip_mask_refs(decompressed) {
        if !ids.contains(&id) {
            consider(
                pos,
                format!(
                    "exception during transcoding: null\nEnclosed Exception:\nfile:{abs}:-1\nCannot find the referenced element:\n\"file:{abs}#{id}\"\nspecified on the element <{tag}> - may be a problem of 'id'"
                ),
            );
        } else if kind == crate::svg::ClipMaskKind::Mask
            && crate::svg::mask_definition_nonempty(decompressed, &id)
        {
            // Batik's mask renderer (MaskRable8Bit offscreen image)
            // dies in JDK color conversion with this message for
            // every rendered mask shape probed.
            consider(
                pos,
                "exception during transcoding: Invalid image layout".to_string(),
            );
        }
    }
    fault.map(|(_, message)| message)
}

/// Byte position of the first `<image>` whose href is WebP data
/// (data-URI mime `image/webp`, or a resolvable file with RIFF/WEBP
/// magic), for document-order fault selection in `check_svg`.
pub(crate) fn svg_webp_image_pos(text: &str, base_dir: &Path) -> Option<usize> {
    let mut search = text;
    let mut offset = 0usize;
    while let Some(at) = search.find("<image") {
        offset += at;
        search = &search[at..];
        let end = search.find('>').map_or(search.len(), |e| e + 1);
        let tag = &search[..end];
        for key in ["href=\"", "href='", "xlink:href=\"", "xlink:href='"] {
            let mut rest = tag;
            while let Some(h) = rest.find(key) {
                let quote = key.as_bytes()[key.len() - 1];
                let after = &rest[h + key.len()..];
                let value: String = after.chars().take_while(|&c| c as u8 != quote).collect();
                if !value.is_empty() && !value.starts_with('#') {
                    let is_webp = if let Some(rest) = value.strip_prefix("data:") {
                        // Data-URI mime dispatch (usvg mirrors this
                        // surface); payload magic is checked on the
                        // emission path's tree walk instead.
                        let mime = rest.split(';').next().unwrap_or_default();
                        mime.eq_ignore_ascii_case("image/webp")
                    } else {
                        resolve_source(base_dir, &value).is_some_and(|path| {
                            std::fs::read(path).is_ok_and(|bytes| {
                                bytes.len() >= 12
                                    && &bytes[0..4] == b"RIFF"
                                    && &bytes[8..12] == b"WEBP"
                            })
                        })
                    };
                    if is_webp {
                        return Some(offset);
                    }
                }
                rest = after;
            }
        }
        offset += end;
        search = &search[end..];
    }
    None
}

/// Byte position of the first `<image>` with an unresolvable file
/// reference, for document-order fault selection in `check_svg`.
pub(crate) fn svg_missing_image_pos(svg: &str, base_dir: &Path) -> Option<usize> {
    let mut search = svg;
    let mut offset = 0usize;
    while let Some(at) = search.find("<image") {
        offset += at;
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
                    return Some(offset);
                }
                rest = after;
            }
        }
        offset += end;
        search = &search[end..];
    }
    None
}
