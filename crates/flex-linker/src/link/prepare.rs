//! `link::prepare`: split from `link.rs`.
use super::types::{AssetError, AssetKind, EmbedAsset, LinkError};
use flex_media::{
    FontOptions, SymbolSource, define_sound_data, extract_symbol_tags, fxg_to_swf_with_images,
    probe_mp3, svg_to_swf_with_fonts, transcode_font, transcode_jpeg,
    transcode_lossless_compressed, transcode_pbj, transcode_png,
};

/// MIME → SWF tag-family hint via `flex-media` (spike wiring for
/// `[Embed]`/transcoder assets: the linker asks which tag family to emit;
/// real bytes flow through [`link_with_assets`]). Returns `None` for
/// unknown MIME types.
#[must_use]
pub fn asset_tag_hint(mime: &str) -> Option<&'static str> {
    flex_media::TranscoderKind::for_mime(mime).map(|k| k.output_tag())
}

/// Prepared (transcoded, owned) buffers for one [`EmbedAsset`].
///
/// Phase separation keeps the borrow checker happy: everything owned
/// here is computed up front, then the tag-emission pass only borrows
/// (the caller's `assets` slice plus this vector, neither mutated
/// during emission).
///
/// `pub` so the CLI movie path (`mxmlc-cli`, which owns real merged ABCs
/// and cannot go through [`link_flex_movie`]'s stub-ABC frames) can run
/// the same pipeline: [`prepare_assets`] → [`emit_asset_tags`] →
/// [`finalize_asset_tags`].
pub enum PreparedAsset {
    Font {
        // Slice 27: payloads are immutable after preparation, so
        // duplicate occurrences share one `Arc` instead of
        // deep-cloning the glyph set per occurrence (the serial
        // loop transcoded per occurrence and never cloned).
        set: std::sync::Arc<flex_media::FontGlyphSet>,
        version: u8,
        /// `DefineFontName.copyright` (name-table notice, fsType text
        /// fallback).
        copyright: String,
        name_index: usize,
    },
    Font4 {
        set_is_bold: bool,
        set_is_italic: bool,
        cff: std::sync::Arc<Vec<u8>>,
    },
    Jpeg {
        asset: std::sync::Arc<flex_media::JpegAsset>,
    },
    Lossless {
        asset: std::sync::Arc<flex_media::LosslessAsset>,
        /// zlib-wrapped pixel data; the SWF writer does not compress
        /// `DefineBitsLossless` payloads, so it is prepared here and the
        /// emitted tag borrows it.
        zlib: std::sync::Arc<Vec<u8>>,
    },
    Jpeg3 {
        asset: std::sync::Arc<flex_media::Jpeg3Asset>,
    },
    Mp3 {
        info: std::sync::Arc<flex_media::Mp3SoundInfo>,
        data: std::sync::Arc<Vec<u8>>,
    },
    Svg {
        build: std::sync::Arc<flex_media::SvgSwfSprite>,
    },
    Fxg {
        build: std::sync::Arc<flex_media::FxgSwf>,
    },
    SwfSymbol {
        source: SymbolSource,
        symbol: String,
        scale9: Option<(f32, f32, f32, f32)>,
    },
    WholeSwf,
    Binary,
}

/// Clone one prepared payload for a duplicate occurrence.
/// `SwfSymbol` never reaches here (unique representatives
/// move instead; see `KindKey::SwfSymbol`).
pub(super) fn clone_prepared(payload: &PreparedAsset) -> PreparedAsset {
    match payload {
        PreparedAsset::Font {
            set,
            version,
            copyright,
            name_index,
        } => PreparedAsset::Font {
            set: std::sync::Arc::clone(set),
            version: *version,
            copyright: copyright.clone(),
            name_index: *name_index,
        },
        PreparedAsset::Font4 {
            set_is_bold,
            set_is_italic,
            cff,
        } => PreparedAsset::Font4 {
            set_is_bold: *set_is_bold,
            set_is_italic: *set_is_italic,
            cff: std::sync::Arc::clone(cff),
        },
        PreparedAsset::Jpeg { asset } => PreparedAsset::Jpeg {
            asset: std::sync::Arc::clone(asset),
        },
        PreparedAsset::Lossless { asset, zlib } => PreparedAsset::Lossless {
            asset: std::sync::Arc::clone(asset),
            zlib: std::sync::Arc::clone(zlib),
        },
        PreparedAsset::Jpeg3 { asset } => PreparedAsset::Jpeg3 {
            asset: std::sync::Arc::clone(asset),
        },
        PreparedAsset::Mp3 { info, data } => PreparedAsset::Mp3 {
            info: std::sync::Arc::clone(info),
            data: std::sync::Arc::clone(data),
        },
        PreparedAsset::Svg { build } => PreparedAsset::Svg {
            build: std::sync::Arc::clone(build),
        },
        PreparedAsset::Fxg { build } => PreparedAsset::Fxg {
            build: std::sync::Arc::clone(build),
        },
        PreparedAsset::SwfSymbol { .. } => {
            unreachable!("SwfSymbol representatives are unique and move at replay")
        }
        PreparedAsset::WholeSwf => PreparedAsset::WholeSwf,
        PreparedAsset::Binary => PreparedAsset::Binary,
    }
}

/// Transcode one font embed: full-face default, ASCII test subset,
/// optional CFF passthrough.
pub(super) fn prepare_font_asset(
    a: &EmbedAsset,
    font_names: &mut Vec<String>,
    asset_err: &dyn Fn(&EmbedAsset, String) -> LinkError,
) -> Result<PreparedAsset, LinkError> {
    let AssetKind::Font {
        face_index,
        unicode_range,
        full_charset,
        define_font3,
        define_font4_passthrough,
        alias,
        declared_style,
    } = &a.kind
    else {
        return Err(asset_err(a, "expected font embed".to_string()));
    };
    let mut opts = FontOptions {
        face_index: *face_index,
        unicode_range: unicode_range.clone(),
        full_charset: *full_charset,
        define_font3: *define_font3,
        declared_style: *declared_style,
    };
    // Java with no `unicodeRange` embeds the whole face
    // (`addAllChars`); the ASCII subset is only a test
    // convenience passed via `unicode_range`.
    if opts.unicode_range.is_none() && !opts.full_charset {
        opts.full_charset = true;
    }
    let ascii: Vec<char> = (' '..='~').collect();
    let t = transcode_font(&a.bytes, &opts, &ascii).map_err(|m| asset_err(a, m))?;
    // `embedAsCFF` only passes through when the face actually carries a
    // `CFF ` table: Java's `FontTranscoder` always requests
    // `stagDefineFont3` (`flex2/compiler/media/FontTranscoder.java:255`),
    // so a TrueType-glyph face embeds as DefineFont3 even with
    // `embedAsCFF="true"`.
    if *define_font4_passthrough && let Some(cff) = t.cff {
        return Ok(PreparedAsset::Font4 {
            set_is_bold: t.set.is_bold,
            set_is_italic: t.set.is_italic,
            cff: std::sync::Arc::new(cff),
        });
    }
    // `DefineFont` carries the `fontName` alias; `DefineFontName` carries
    // the face's real family + copyright notice (Java `FontBuilder`).
    let tag_name = alias.clone().unwrap_or_else(|| a.class_name.clone());
    font_names.push(tag_name);
    Ok(PreparedAsset::Font {
        set: std::sync::Arc::new(t.set),
        version: if *define_font4_passthrough {
            3
        } else {
            t.version
        },
        copyright: t
            .copyright
            .unwrap_or_else(|| t.license.description.to_string()),
        name_index: font_names.len() - 1,
    })
}

/// Transcode one PNG embed: compressed (`Jpeg3`) or lossless, with the
/// scale-9/smoothing shell decided at emission.
pub(super) fn prepare_png_asset(
    a: &EmbedAsset,
    asset_err: &dyn Fn(&EmbedAsset, String) -> LinkError,
) -> Result<PreparedAsset, LinkError> {
    let AssetKind::Png {
        compress, quality, ..
    } = &a.kind
    else {
        return Err(asset_err(a, "expected PNG embed".to_string()));
    };
    if *compress {
        let asset = transcode_lossless_compressed(&a.bytes, *quality, true)
            .map_err(|e| asset_err(a, e.to_string()))?;
        Ok(PreparedAsset::Jpeg3 {
            asset: std::sync::Arc::new(asset),
        })
    } else {
        if quality.is_some() {
            return Err(asset_err(
                a,
                flex_media::ImageError::QualityRequiresCompression.to_string(),
            ));
        }
        let asset = transcode_png(&a.bytes).map_err(|e| asset_err(a, e.to_string()))?;
        let zlib = flex_media::zlib_compress_best(asset.argb.as_slice());
        Ok(PreparedAsset::Lossless {
            asset: std::sync::Arc::new(asset),
            zlib: std::sync::Arc::new(zlib),
        })
    }
}

/// [`prepare_assets`] with a worker cap (slice 23): at
/// `jobs > 1` identical assets (same kind inputs + bytes)
/// transcode once (content+args dedup) and representatives
/// transcode concurrently on a cached pool, collected in
/// asset order; replay shares the immutable `Arc` payloads
/// (taking the last occurrence's) and re-derives font
/// name indices per occurrence, so output bytes, font
/// names and the first error in asset order match the
/// serial loop exactly. `jobs <= 1`, singletons and
/// pool-build failures take the serial loop on one spawned
/// worker (FLEX-253).
pub(super) type PreparedAssets = Result<(Vec<PreparedAsset>, Vec<String>), LinkError>;

pub fn prepare_assets_with_jobs(assets: &[EmbedAsset], jobs: usize) -> PreparedAssets {
    if jobs > 1
        && assets.len() > 1
        && let Some(result) = super::prepare_par::prepare_assets_parallel(assets, jobs)
    {
        return result;
    }
    if assets.is_empty() {
        return prepare_assets(assets);
    }
    // FLEX-253: sequential prepare on one spawned worker.
    super::prepare_par::run_on_worker(|| prepare_assets(assets))
}

/// Transcode every embed up front (MIME work first so `AssetError`s
/// surface before any tag is written).
///
/// `pub` for the CLI movie path (see [`PreparedAsset`]).
pub fn prepare_assets(
    assets: &[EmbedAsset],
) -> Result<(Vec<PreparedAsset>, Vec<String>), LinkError> {
    let asset_err = |a: &EmbedAsset, message: String| {
        LinkError::Asset(AssetError::Transcode {
            class_name: a.class_name.clone(),
            message,
        })
    };
    let mut prepared = Vec::with_capacity(assets.len());
    // `SymbolClass` names in emission order (root pushed by the caller):
    // font aliases live here so `DefineFont` borrows stay valid while
    // later assets are still prepared.
    let mut font_names: Vec<String> = Vec::new();
    for a in assets {
        let p = match &a.kind {
            AssetKind::Font { .. } => prepare_font_asset(a, &mut font_names, &asset_err)?,
            AssetKind::Jpeg { .. } => {
                let asset = transcode_jpeg(&a.bytes).map_err(|e| asset_err(a, e.to_string()))?;
                PreparedAsset::Jpeg {
                    asset: std::sync::Arc::new(asset),
                }
            }
            AssetKind::Png { .. } => prepare_png_asset(a, &asset_err)?,
            AssetKind::Mp3 => {
                let (info, stripped) =
                    probe_mp3(&a.bytes).map_err(|e| asset_err(a, e.to_string()))?;
                PreparedAsset::Mp3 {
                    info: std::sync::Arc::new(info),
                    data: std::sync::Arc::new(define_sound_data(stripped)),
                }
            }
            AssetKind::Svg => {
                // Shape ids are assigned at emission; parse once here and
                // renumber there (see the emit pass). Batik's
                // SpriteGraphics2D resolves fonts from the AWT system
                // database (`SpriteTranscoder.getDefaultFontFamily`) and
                // vectorizes text via `AbstractGraphics2D.drawStringAsShape`
                // (`modules/swfutils/src/java/flash/graphics/g2d/
                // AbstractGraphics2D.java:117-126`): every SVG `<text>`
                // becomes a filled DefineShape, never a bare sprite. usvg's
                // default NoFonts resolver drops text subtrees, so wire the
                // system font database the same way.
                let build = svg_to_swf_with_fonts(&a.bytes, 0, 0, &[], true)
                    .map_err(|m| asset_err(a, m))?;
                PreparedAsset::Svg {
                    build: std::sync::Arc::new(build),
                }
            }
            AssetKind::Pbj => {
                // Magic-validated verbatim passthrough (see `flex_media::pbj`).
                transcode_pbj(&a.bytes).map_err(|e| asset_err(a, e.to_string()))?;
                PreparedAsset::Binary
            }
            AssetKind::Fxg { images, .. } => {
                let build =
                    fxg_to_swf_with_images(&a.bytes, 0, images).map_err(|m| asset_err(a, m))?;
                PreparedAsset::Fxg {
                    build: std::sync::Arc::new(build),
                }
            }
            AssetKind::SwfSymbol { symbol, scale9 } => {
                let source = SymbolSource::load(&a.bytes).map_err(|m| asset_err(a, m))?;
                // Validate now (missing symbols fail before any tag emits).
                extract_symbol_tags(&source, symbol, 1).map_err(|m| asset_err(a, m))?;
                PreparedAsset::SwfSymbol {
                    source,
                    symbol: symbol.clone(),
                    scale9: *scale9,
                }
            }
            AssetKind::WholeSwf => PreparedAsset::WholeSwf,
            AssetKind::Binary => PreparedAsset::Binary,
        };
        prepared.push(p);
    }
    Ok((prepared, font_names))
}

// ---------------------------------------------------------------------------
