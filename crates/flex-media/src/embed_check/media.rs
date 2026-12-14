//! Image / movie / sound / SVG validation (`doTranscode` order).

use std::path::Path;

use super::Checker;
use super::font::{is_bold, is_italic};
use super::transcode::{EmbedResolveContext, absolutize, resolve_embed, resolve_source};

/// `MovieTranscoder.doTranscode` order: resolve → symbol/font checks →
/// scale-grid corners.
pub(crate) fn check_movie(
    ctx: &EmbedResolveContext<'_>,
    source: &str,
    symbol: Option<&str>,
    checker: &mut Checker<'_>,
) {
    let base_dir = ctx.base_dir;
    let Some(resolved) = resolve_embed(ctx, source, checker.arg("_resolvedSource")) else {
        let col = checker.col;
        checker.fail(
            format!("unable to resolve '{source}' for transcoding"),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    let bytes =
        super::transcode::read_resolved_bytes(base_dir, source, &resolved).unwrap_or_default();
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
        let bold = is_bold(checker.arg("fontWeight"));
        let italic = is_italic(checker.arg("fontStyle"));
        if !swf_has_font(&bytes, &font_name, bold, italic) {
            let weight = if bold { "bold" } else { "normal" };
            let style = if italic { "italic" } else { "regular" };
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
pub(crate) fn check_sound(ctx: &EmbedResolveContext<'_>, source: &str, checker: &mut Checker<'_>) {
    let base_dir = ctx.base_dir;
    let Some(resolved) = resolve_embed(ctx, source, checker.arg("_resolvedSource")) else {
        let col = checker.col;
        checker.fail(
            format!("unable to resolve '{source}' for transcoding"),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    let bytes =
        super::transcode::read_resolved_bytes(base_dir, source, &resolved).unwrap_or_default();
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
pub(crate) fn check_image(ctx: &EmbedResolveContext<'_>, source: &str, checker: &mut Checker<'_>) {
    let base_dir = ctx.base_dir;
    let Some(resolved) = resolve_embed(ctx, source, checker.arg("_resolvedSource")) else {
        let col = checker.col;
        checker.fail(
            format!("unable to resolve '{source}' for transcoding"),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    let bytes =
        super::transcode::read_resolved_bytes(base_dir, source, &resolved).unwrap_or_default();
    let decoded = image::load_from_memory(&bytes).is_ok();
    if !decoded {
        // A truncated JPEG (no SOS segment) makes the JDK decoder print
        // its premature-end lines to stderr before the failure block.
        if jpeg_premature_end(&bytes) {
            checker.prefix = Some(JPEG_TRUNCATED_TRACE.to_string());
        }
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
/// (Batik throws a null-CSS-engine NPE otherwise).
pub(crate) fn check_svg(ctx: &EmbedResolveContext<'_>, source: &str, checker: &mut Checker<'_>) {
    let base_dir = ctx.base_dir;
    let Some(resolved) = resolve_embed(ctx, source, checker.arg("_resolvedSource")) else {
        let col = checker.col;
        checker.fail(
            format!("unable to resolve '{source}' for transcoding"),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    let bytes =
        super::transcode::read_resolved_bytes(base_dir, source, &resolved).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    if svg_has_missing_image(&text, base_dir) {
        // Batik dies with a helpful-NPE inside `getCSSEngine()` when an
        // `<image>` href cannot be loaded (`imgDocument` null); the
        // transcoder wraps that JVM message verbatim.
        let col = checker.col;
        checker.fail(
            "exception during transcoding: Cannot invoke \
             \"org.apache.flex.forks.batik.dom.svg.SVGOMDocument.getCSSEngine()\" \
             because \"imgDocument\" is null"
                .to_string(),
            false,
            Some(col),
        );
        checker.unable(source);
    }
}

/// FXG embed: resolve, then require a classifiable `Graphic`
/// document (`FlexFXG2SWFTranscoder.transcode` root check,
/// `FlexFXG2SWFTranscoder.java:125-186`; failures wrap as
/// `ExceptionWhileTranscoding`, `AbstractTranscoder.java:416-425`).
pub(crate) fn check_fxg(ctx: &EmbedResolveContext<'_>, source: &str, checker: &mut Checker<'_>) {
    let base_dir = ctx.base_dir;
    let Some(resolved) = resolve_embed(ctx, source, checker.arg("_resolvedSource")) else {
        let col = checker.col;
        checker.fail(
            format!("unable to resolve '{source}' for transcoding"),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    let bytes =
        super::transcode::read_resolved_bytes(base_dir, source, &resolved).unwrap_or_default();
    if let Err(message) = crate::fxg::transcode_fxg(&bytes) {
        let col = checker.col;
        checker.fail(
            format!("exception during transcoding: {message}"),
            false,
            Some(col),
        );
        checker.unable(source);
    }
}

/// JDK decoder stderr for a JPEG with no SOS segment, verbatim.
const JPEG_TRUNCATED_TRACE: &str = "\
Corrupt JPEG data: premature end of data segment
sun.awt.image.ImageFormatException: Invalid JPEG file structure: missing SOS marker
\tat java.desktop/sun.awt.image.JPEGImageDecoder.readImage(Native Method)
\tat java.desktop/sun.awt.image.JPEGImageDecoder.produceImage(JPEGImageDecoder.java:136)
\tat java.desktop/sun.awt.image.InputStreamImageSource.doFetch(InputStreamImageSource.java:247)
\tat java.desktop/sun.awt.image.ImageFetcher.fetchloop(ImageFetcher.java:206)
\tat java.desktop/sun.awt.image.ImageFetcher.run(ImageFetcher.java:170)";

/// True when `bytes` are JPEG data whose marker walk ends (or runs off
/// the buffer) before any SOS segment — the JDK's "premature end of data
/// segment" / "missing SOS marker" condition.
fn jpeg_premature_end(bytes: &[u8]) -> bool {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return false;
    }
    let mut pos = 2;
    while pos + 1 < bytes.len() {
        if bytes[pos] != 0xFF {
            return false;
        }
        let marker = bytes[pos + 1];
        match marker {
            0xDA => return false, // SOS present
            0xD9 => return true,  // EOI before SOS
            0x01 | 0xD0..=0xD8 => {
                pos += 2; // standalone markers carry no length
            }
            _ => {
                if pos + 3 >= bytes.len() {
                    return true;
                }
                let len = usize::from(u16::from_be_bytes([bytes[pos + 2], bytes[pos + 3]]));
                if len < 2 || pos + 2 + len > bytes.len() {
                    return true;
                }
                pos += 2 + len;
            }
        }
    }
    true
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

/// Whether the SWF dictionary defines the requested font face.
///
/// Mirrors the reference lookup behind `MissingFontFace`:
/// `MovieTranscoder.extractDefineFont` calls `dict.getFontFace(fontName, bold,
/// italic)` and throws when it returns null
/// (`modules/compiler/src/java/flex2/compiler/media/MovieTranscoder.java:230-242`).
/// `Dictionary.getFontFace` looks up the key built by `makeFontKey`
/// (`modules/swfutils/src/java/flash/swf/Dictionary.java:153-164`):
/// `name + "_bold_"/"_normal_" + "_italic"/"_regular"`. Faces are registered
/// as each font tag is decoded (`Dictionary.addFontFace`, `Dictionary.java:157-160`;
/// `TagDecoder.java:865, 894, 2128`), so a tag defines `fontName` only when its
/// own name and bold/italic flags produce the same key.
pub(crate) fn swf_has_font(bytes: &[u8], font_name: &str, bold: bool, italic: bool) -> bool {
    let Ok(buf) = swf::decompress_swf(bytes) else {
        return false;
    };
    let Ok(movie) = swf::parse_swf(&buf) else {
        return false;
    };
    movie.tags.iter().any(|tag| match tag {
        // DefineFont2/3: name and flags live in the tag; the reader maps the
        // SWF flag byte to IS_BOLD/IS_ITALIC (TagDecoder.java:788-793, 864-865).
        swf::Tag::DefineFont2(font) => {
            font.name.as_bytes() == font_name.as_bytes()
                && font.flags.contains(swf::FontFlag::IS_BOLD) == bold
                && font.flags.contains(swf::FontFlag::IS_ITALIC) == italic
        }
        // DefineFont4 (CFF/embedAsCFF): name and flags live in the tag
        // (TagDecoder.java:869-895).
        swf::Tag::DefineFont4(font) => {
            font.name.as_bytes() == font_name.as_bytes()
                && font.is_bold == bold
                && font.is_italic == italic
        }
        // Plain DefineFont1 is registered before its DefineFontInfo is read,
        // so at registration time getFontName() is null and the flags are
        // false (DefineFont1.java:73-100; TagDecoder.java:1958-1972, 2106-2128).
        // Java string concatenation makes that key the literal "null_normal_regular".
        swf::Tag::DefineFont(_) => font_name == "null" && !bold && !italic,
        _ => false,
    })
}
