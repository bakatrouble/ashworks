//! `[Embed]` staging: metadata args → [`EmbedAsset`] (transcoder routing).
//!
//! Split from [`prepare`](super::prepare): routing plus file reads live
//! here so the emission pass stays under the layout cap. Mirrors the
//! `EmbedUtil.transcode` MIME/arg dispatch; validation (reference
//! diagnostics) stays in `flex-media::embed_check` and the driver.

use super::types::{AssetKind, EmbedAsset};

/// One scraped `[Embed]` block for staging: the generated asset class name
/// plus ordered metadata args (named `key="value"` pairs and bare
/// positional values), exactly as the source declares them.
#[derive(Debug, Clone)]
pub struct EmbedSpec {
    /// Generated asset class (e.g. `Main_F1`, `_class_embed_css_0`).
    pub class_name: String,
    /// Named args in source order.
    pub args: Vec<(String, String)>,
    /// Bare positional values in source order.
    pub positional: Vec<String>,
}

/// Staging failure, mirroring the reference transcode-time errors.
///
/// The field formerly named `source` is the embed path, not an error
/// source: it was renamed to `embed_path` so thiserror does not treat
/// it as an implied `#[source]` (`String` is not an `Error`). Display
/// text and `Error::source()` (always `None`) are unchanged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CollectError {
    /// `unable to resolve '{embed_path}' for transcoding` (missing file).
    #[error("unable to resolve '{embed_path}' for transcoding")]
    Unresolved { embed_path: String },
    /// No transcoder for the MIME/extension.
    #[error("unable to transcode '{embed_path}'")]
    UnknownKind { embed_path: String },
    /// A scale grid that is partial or unparseable.
    #[error("the scaling grid for '{embed_path}' must have all four corners defined")]
    InvalidGrid { embed_path: String },
}

/// Generated RichText wrapper class names for one FXG view, in
/// registration (generation) order: the adapter registers each
/// `<view>_Text<seed>` generated class beside the view unit's embed
/// classes; the linker binds them to their text sprites in this order
/// (`FlexFXG2SWFTranscoder.flexText` additional symbol classes).
#[must_use]
pub fn fxg_text_wrapper_names(embed_classes: &[(String, String)], class_name: &str) -> Vec<String> {
    let prefix = format!("{class_name}_Text");
    embed_classes
        .iter()
        .map(|(qname, _)| qname.clone())
        .filter(|qname| qname.starts_with(&prefix))
        .collect()
}

/// Route one `[Embed]` spec to its linker asset, reading `source` (+ the
/// `symbol` split) relative to `base_dir` and picking the transcoder by
/// `mimeType` (else extension) — the `EmbedUtil.transcode` routing.
/// `skinClass`-only embeds need no SWF tags (the skin class compiles
/// normally), so they stage nothing.
pub fn collect_embed_assets(
    base_dir: &std::path::Path,
    embeds: &[EmbedSpec],
) -> Result<Vec<EmbedAsset>, CollectError> {
    let ctx = flex_media::EmbedResolveContext::new(base_dir);
    collect_embed_assets_with_context(base_dir, embeds, &ctx)
}

/// [`collect_embed_assets`] under an explicit resolve context: the
/// `AtEmbed.resolveSource` chain (`EmbedUtil.java:60-72`) — leading-
/// slash sources resolve under the owning source's path root, then
/// the `SourcePath` directories, then absolute paths.
pub fn collect_embed_assets_with_context(
    base_dir: &std::path::Path,
    embeds: &[EmbedSpec],
    ctx: &flex_media::EmbedResolveContext<'_>,
) -> Result<Vec<EmbedAsset>, CollectError> {
    let mut assets = Vec::with_capacity(embeds.len());
    for embed in embeds {
        if let Some(asset) = collect_one_embed(base_dir, embed, ctx)? {
            assets.push(asset);
        }
    }
    Ok(assets)
}

fn embed_arg<'a>(embed: &'a EmbedSpec, key: &str) -> Option<&'a str> {
    embed
        .args
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

/// `true`/`True`/`TRUE` (Java `Boolean` parsing).
fn is_true_flag(embed: &EmbedSpec, key: &str) -> bool {
    embed_arg(embed, key).is_some_and(|value| value.eq_ignore_ascii_case("true"))
}

/// Declared `(bold, italic)` from the `fontWeight`/`fontStyle` embed
/// params (`FontTranscoder.getFontStyle` + `isBold`/`isItalic`):
/// present only when either param appears; the absent dimension
/// defaults to not-bold/not-italic like Java's "normal" defaults.
fn declared_style(embed: &EmbedSpec) -> Option<(bool, bool)> {
    let weight = embed_arg(embed, "fontWeight");
    let style = embed_arg(embed, "fontStyle");
    (weight.is_some() || style.is_some()).then(|| {
        let bold = weight.is_some_and(|value| {
            let value = value.trim().to_ascii_lowercase();
            value.starts_with("bold") || value.parse::<i32>().is_ok_and(|w| w >= 700)
        });
        let italic = style.is_some_and(|value| {
            let value = value.trim().to_ascii_lowercase();
            value == "italic" || value == "oblique"
        });
        (bold, italic)
    })
}

fn collect_one_embed(
    base_dir: &std::path::Path,
    embed: &EmbedSpec,
    ctx: &flex_media::EmbedResolveContext<'_>,
) -> Result<Option<EmbedAsset>, CollectError> {
    let mut source = embed_arg(embed, "source").map(str::to_string);
    if source.is_none() {
        source = embed.positional.first().cloned();
    }
    let mut symbol = embed_arg(embed, "symbol").map(str::to_string);
    if let Some(raw) = source.clone()
        && let Some(hash) = raw.find('#')
    {
        source = Some(raw[..hash].to_string());
        if symbol.is_none() {
            symbol = Some(raw[hash + 1..].to_string());
        }
    }
    let Some(source) = source else {
        // Sourceless embeds (`skinClass`, `systemFont`) stage no file
        // asset; validation (not staging) reports misuse.
        return Ok(None);
    };
    let mime = embed_arg(embed, "mimeType")
        .map(str::to_string)
        .or_else(|| {
            source
                .rsplit('.')
                .next()
                .and_then(mime_for_embed_extension)
                .map(str::to_string)
        });
    let Some(mime) = mime else {
        return Err(CollectError::UnknownKind { embed_path: source });
    };
    // Compiler-resolved SWC sources (`archive.swc$entry`) read the zip
    // entry; the entry name drives MIME routing below. Other sources
    // resolve through the `AtEmbed.resolveSource` chain (leading-slash
    // sources under the path root / SourcePath dirs first).
    let (bytes, entry_source) = if let Some(idx) = source.find(".swc$") {
        let archive = &source[..idx + 4];
        let entry = &source[idx + 5..];
        let archive_path = flex_media::resolve_embed(ctx, archive, None)
            .filter(|p| p.is_file())
            .unwrap_or_else(|| base_dir.join(archive));
        let bytes =
            read_zip_entry(&archive_path, entry).ok_or_else(|| CollectError::Unresolved {
                embed_path: source.clone(),
            })?;
        (bytes, entry.to_string())
    } else {
        let path = flex_media::resolve_embed(ctx, &source, None)
            .filter(|p| p.is_file())
            .ok_or_else(|| CollectError::Unresolved {
                embed_path: source.clone(),
            })?;
        let bytes = std::fs::read(&path).map_err(|_| CollectError::Unresolved {
            embed_path: source.clone(),
        })?;
        (bytes, source.clone())
    };
    // `XMLTranscoder` generates a class with a static `data:XML`
    // literal and no `DefineTag`: nothing stages at link time (the
    // generated unit still links through the embed dependency).
    if mime.eq_ignore_ascii_case("text/xml") {
        return Ok(None);
    }
    let kind = embed_kind(embed, &entry_source, &mime, symbol)?;
    // `PBJTranscoder` splits the embed in two: the `Shader` subclass
    // (the var's class) carries no tag; its `ByteArray` subclass
    // (`<Class>ByteArray`) owns the `DefineBinaryData`, bound by name
    // but not exported (the binary tag is unnamed).
    if matches!(kind, AssetKind::Pbj) {
        let byte_class = format!("{}ByteArray", embed.class_name);
        return Ok(Some(EmbedAsset::new(&byte_class, kind, bytes).unexported()));
    }
    // Symbol-carrying transcoders (SVG, MP3, FXG, SWF symbol
    // extraction) export their class through `ExportAssets` (the tag
    // carries a name: `MovieTranscoder.extractDefineTag` keeps it);
    // bitmaps and fonts stay bound, not exported.
    let symbol_export = matches!(
        kind,
        AssetKind::Svg | AssetKind::Mp3 | AssetKind::Fxg { .. } | AssetKind::SwfSymbol { .. }
    );
    let asset = EmbedAsset::new(&embed.class_name, kind, bytes);
    Ok(Some(if symbol_export {
        asset
    } else {
        asset.unexported()
    }))
}

/// File extension → MIME type (`MimeMappings` subset for `[Embed]`).
fn mime_for_embed_extension(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "gif" => Some("image/gif"),
        "mp3" => Some("audio/mpeg"),
        "svg" => Some("image/svg"),
        "swf" => Some("application/x-shockwave-flash"),
        "xml" => Some("text/xml"),
        "txt" => Some("application/octet-stream"),
        "ttf" => Some("application/x-font-truetype"),
        "ttc" => Some("application/x-font-ttc"),
        "otf" => Some("application/x-font-opentype"),
        "dfont" => Some("application/x-dfont"),
        "pbj" => Some("application/x-pbj"),
        "fxg" => Some("text/fxg"),
        _ => None,
    }
}

/// Per-kind args for one routed embed.
fn embed_kind(
    embed: &EmbedSpec,
    source: &str,
    mime: &str,
    symbol: Option<String>,
) -> Result<AssetKind, CollectError> {
    let scale9 = scale9_grid(embed, source)?;
    let smoothing = is_true_flag(embed, "smoothing");
    let kind = match mime.to_ascii_lowercase().as_str() {
        "application/x-font-truetype"
        | "application/x-font-opentype"
        | "application/x-font"
        | "application/x-font-ttc"
        | "application/x-dfont" => {
            let cff = is_true_flag(embed, "embedAsCFF");
            AssetKind::Font {
                face_index: 0,
                unicode_range: embed_arg(embed, "unicodeRange").map(str::to_string),
                full_charset: false,
                define_font3: !cff,
                define_font4_passthrough: cff,
                alias: embed_arg(embed, "fontName")
                    .or_else(|| embed_arg(embed, "fontFamily"))
                    .map(str::to_string),
                declared_style: declared_style(embed),
            }
        }
        "image/jpeg" | "image/jpg" => AssetKind::Jpeg { scale9, smoothing },
        "image/png" | "image/gif" => {
            let compress = is_true_flag(embed, "compression");
            let quality = match embed_arg(embed, "quality") {
                Some(raw) => Some(raw.parse::<u8>().map_err(|_| CollectError::UnknownKind {
                    embed_path: source.to_string(),
                })?),
                None => None,
            };
            AssetKind::Png {
                compress,
                quality,
                scale9,
                smoothing,
            }
        }
        "audio/mpeg" => AssetKind::Mp3,
        "image/svg" | "image/svg-xml" => AssetKind::Svg,
        "application/x-shockwave-flash" => match symbol {
            Some(symbol) => AssetKind::SwfSymbol { symbol, scale9 },
            // Whole-SWF embeds get the loader-asset empty sprite; the
            // bytes ride the generated `dataClass` binary embed.
            None => AssetKind::WholeSwf,
        },
        "application/x-pbj" => AssetKind::Pbj,
        "text/fxg" => AssetKind::Fxg {
            images: Vec::new(),
            text_wrappers: Vec::new(),
        },
        "text/xml" | "application/octet-stream" => AssetKind::Binary,
        _ => {
            return Err(CollectError::UnknownKind {
                embed_path: source.to_string(),
            });
        }
    };
    Ok(kind)
}

/// All-or-nothing scale-9 corners (partial grids are a staging error).
fn scale9_grid(
    embed: &EmbedSpec,
    source: &str,
) -> Result<Option<(f32, f32, f32, f32)>, CollectError> {
    let corners = [
        "scaleGridTop",
        "scaleGridLeft",
        "scaleGridBottom",
        "scaleGridRight",
    ];
    let values: Vec<Option<f32>> = corners
        .iter()
        .map(|key| embed_arg(embed, key).and_then(|raw| raw.parse::<f32>().ok()))
        .collect();
    let present = values.iter().filter(|v| v.is_some()).count();
    if present == 0 {
        return Ok(None);
    }
    if present != corners.len() {
        return Err(CollectError::InvalidGrid {
            embed_path: source.to_string(),
        });
    }
    let mut numbers = values.into_iter().flatten();
    let grid = (
        numbers.next().unwrap_or(0.0),
        numbers.next().unwrap_or(0.0),
        numbers.next().unwrap_or(0.0),
        numbers.next().unwrap_or(0.0),
    );
    Ok(Some(grid))
}

/// Read one entry from a SWC zip archive (compiler-resolved embed
/// sources of the form `archive.swc$entry`).
fn read_zip_entry(archive: &std::path::Path, entry: &str) -> Option<Vec<u8>> {
    use std::io::Read as _;
    let file = std::fs::File::open(archive).ok()?;
    let mut zip = zip::ZipArchive::new(file).ok()?;
    let mut entry_file = zip.by_name(entry).ok()?;
    let mut bytes = Vec::new();
    entry_file.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}
