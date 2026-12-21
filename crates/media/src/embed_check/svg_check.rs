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
    for (pos, id, tag, kind) in crate::svg::svg_refs(decompressed) {
        if !ids.contains(&id) {
            consider(
                pos,
                format!(
                    "exception during transcoding: null\nEnclosed Exception:\nfile:{abs}:-1\nCannot find the referenced element:\n\"file:{abs}#{id}\"\nspecified on the element <{tag}> - may be a problem of 'id'"
                ),
            );
        } else if kind == crate::svg::RefKind::Mask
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

/// Every `href`/`xlink:href` value of every `<image>` element, in
/// document order, paired with the byte offset of the element's
/// `<`. Quick-xml events (exact `image` name, real attributes):
/// tags inside comments/CDATA, `<imagefoo>`, `data-href=`
/// lookalikes and `href=` text inside other attribute values no
/// longer count, and a quoted `>` no longer truncates the tag.
/// A syntax error ends the scan with what was collected.
fn image_hrefs(text: &str) -> Vec<(usize, String)> {
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;
    let mut reader = Reader::from_str(text);
    reader.config_mut().check_end_names = false;
    let mut out = Vec::new();
    loop {
        let at = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.name().as_ref() == "image" => {
                for attr in e.attributes().flatten() {
                    let key = attr.key.as_ref();
                    if key == "href" || key == "xlink:href" {
                        out.push((at, attr.value.into_owned()));
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    out
}

/// Byte position of the first `<image>` whose href is WebP data
/// (data-URI mime `image/webp`, or a resolvable file with RIFF/WEBP
/// magic), for document-order fault selection in `check_svg`.
pub(crate) fn svg_webp_image_pos(text: &str, base_dir: &Path) -> Option<usize> {
    for (offset, value) in image_hrefs(text) {
        if value.is_empty() || value.starts_with('#') {
            continue;
        }
        let is_webp = if let Some(rest) = value.strip_prefix("data:") {
            // Data-URI mime dispatch (usvg mirrors this
            // surface); payload magic is checked on the
            // emission path's tree walk instead.
            let mime = rest.split(';').next().unwrap_or_default();
            mime.eq_ignore_ascii_case("image/webp")
        } else {
            resolve_source(base_dir, &value).is_some_and(|path| {
                std::fs::read(path).is_ok_and(|bytes| {
                    bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
                })
            })
        };
        if is_webp {
            return Some(offset);
        }
    }
    None
}

/// Byte position of the first `<image>` with an unresolvable file
/// reference, for document-order fault selection in `check_svg`.
pub(crate) fn svg_missing_image_pos(svg: &str, base_dir: &Path) -> Option<usize> {
    for (offset, value) in image_hrefs(svg) {
        if !value.is_empty()
            && !value.starts_with('#')
            && !value.starts_with("data:")
            && resolve_source(base_dir, &value).is_none()
        {
            return Some(offset);
        }
    }
    None
}
