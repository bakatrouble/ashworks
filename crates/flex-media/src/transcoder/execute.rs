//! Unified `[Embed]` execution (`EmbedUtil.transcode` worker +
//! per-kind `doTranscode` delegation).
//!
//! Java map: the private worker in `EmbedUtil.java:160-262` after
//! routing (see `super::dispatch`), plus
//! `AbstractTranscoder.transcode` attribute gate
//! (`AbstractTranscoder.java:96-112`) and each kind's `doTranscode`.

use super::TranscoderKind;
use super::dispatch::{
    DispatchOutcome, EmbedContext, EmbedRequest, EmbedTranscodeError, TranscodedAsset, route_embed,
};
use super::font_dispatch::transcode_font_embed;
use crate::fxg::transcode_fxg_symbol_class;
use crate::image::{ImageError, transcode_jpeg, transcode_lossless_compressed, transcode_png};
use crate::mp3::{define_sound_data, probe_mp3};
use crate::pbj::transcode_pbj;
use crate::svg::transcode_svg;
use crate::swf_symbol::{SymbolSource, extract_symbol_tags};

fn resolve_source_bytes(
    req: &EmbedRequest,
    ctx: &EmbedContext<'_>,
) -> Result<Vec<u8>, EmbedTranscodeError> {
    let Some(source) = &req.source else {
        return Err(EmbedTranscodeError::MissingSource);
    };
    (ctx.resolve)(source).ok_or_else(|| EmbedTranscodeError::UnableToResolve {
        path: source.clone(),
    })
}

fn exception(message: impl Into<String>) -> EmbedTranscodeError {
    EmbedTranscodeError::ExceptionWhileTranscoding {
        message: message.into(),
    }
}

/// The `AbstractTranscoder.transcode` attribute gate
/// (`AbstractTranscoder.java:101-112`): `_`-prefixed keys,
/// `source`/`mimeType`/`exportSymbol` (case-insensitive), and
/// `original` pass; anything else must be supported by the kind.
fn check_attributes(
    req: &EmbedRequest,
    kind: TranscoderKind,
    mime: &str,
) -> Result<(), EmbedTranscodeError> {
    let supported = kind.supported_attributes(mime);
    for (attr, _) in &req.attributes {
        if attr.starts_with('_')
            || attr.eq_ignore_ascii_case("source")
            || attr.eq_ignore_ascii_case("mimeType")
            || attr.eq_ignore_ascii_case("exportSymbol")
            || attr == "original"
        {
            continue;
        }
        if !supported.contains(&attr.as_str()) {
            return Err(EmbedTranscodeError::UnsupportedAttribute {
                attribute: attr.clone(),
                class_name: kind.java_class_name(mime).to_string(),
            });
        }
    }
    Ok(())
}

/// Unified `[Embed]` transcode (`EmbedUtil.transcode`,
/// `EmbedUtil.java:46-262`, minus the compilation-unit asset cache
/// the caller owns).
pub fn transcode_embed(
    req: &EmbedRequest,
    ctx: &EmbedContext<'_>,
) -> Result<DispatchOutcome, EmbedTranscodeError> {
    let routed = route_embed(
        req.mime_type.as_deref(),
        req.source.as_deref(),
        req.skin_class.as_deref(),
        req.symbol.as_deref(),
        req.export_symbol.as_deref(),
        &req.class_name,
    )?;
    check_attributes(req, routed.kind, &routed.mime_type)?;
    let mut logged = Vec::new();
    let asset = match routed.kind {
        TranscoderKind::Skin => {
            let skin_class = req.skin_class.clone().unwrap_or_default();
            // `SkinTranscoder.doTranscode` (`:64-82`): codegen gate
            // first, then the `findSourceByQName` lookup.
            if !req.generate_code {
                return Err(EmbedTranscodeError::EmbedRequiresCodegen {
                    origin: req
                        .arg("original")
                        .map_or_else(|| req.source.clone().unwrap_or_default(), str::to_string),
                    class_name: req.class_name.clone(),
                });
            }
            if !(ctx.find_skin_source)(&skin_class) {
                return Err(EmbedTranscodeError::SkinClassNotFound {
                    class_name: skin_class,
                });
            }
            TranscodedAsset::Skin { skin_class }
        }
        TranscoderKind::Font => {
            let outcome = transcode_font_embed(req, ctx.resolve)?;
            logged = outcome.logged;
            TranscodedAsset::Font(outcome.transcode)
        }
        TranscoderKind::Jpeg => {
            let bytes = resolve_source_bytes(req, ctx)?;
            TranscodedAsset::Jpeg(
                transcode_jpeg(&bytes).map_err(|e: ImageError| exception(e.to_string()))?,
            )
        }
        TranscoderKind::LosslessImage => transcode_lossless(req, ctx)?,
        TranscoderKind::Mp3Sound => {
            let bytes = resolve_source_bytes(req, ctx)?;
            let (info, stripped) = probe_mp3(&bytes).map_err(|e| exception(e.to_string()))?;
            TranscodedAsset::Sound {
                info,
                data: define_sound_data(stripped),
            }
        }
        TranscoderKind::Svg => {
            let bytes = resolve_source_bytes(req, ctx)?;
            TranscodedAsset::Svg(transcode_svg(&bytes).map_err(exception)?)
        }
        TranscoderKind::Fxg => {
            let bytes = resolve_source_bytes(req, ctx)?;
            let (package, short) = match req.class_name.rsplit_once('.') {
                Some((pkg, short)) => (pkg.to_string(), short.to_string()),
                None => (String::new(), req.class_name.clone()),
            };
            TranscodedAsset::Fxg(
                transcode_fxg_symbol_class(&bytes, 1, &package, &short, ctx.fxg_resolver)
                    .map_err(exception)?,
            )
        }
        TranscoderKind::Movie => {
            let bytes = resolve_source_bytes(req, ctx)?;
            let symbol = req
                .symbol
                .clone()
                .or_else(|| req.arg("symbol").map(str::to_string));
            if let Some(symbol_name) = &symbol {
                // `MovieTranscoder.extractDefineTag` dictionary lookup.
                let source = SymbolSource::load(&bytes).map_err(exception)?;
                extract_symbol_tags(&source, symbol_name, 1).map_err(exception)?;
            }
            TranscodedAsset::Movie { bytes, symbol }
        }
        TranscoderKind::Data => TranscodedAsset::Binary(resolve_source_bytes(req, ctx)?),
        TranscoderKind::Pbj => {
            let bytes = resolve_source_bytes(req, ctx)?;
            transcode_pbj(&bytes).map_err(|e| exception(e.to_string()))?;
            TranscodedAsset::Binary(bytes)
        }
    };
    Ok(DispatchOutcome {
        kind: routed.kind,
        mime_type: routed.mime_type,
        export_symbol: routed.export_symbol,
        asset,
        logged,
    })
}

/// `LosslessImageTranscoder.getImage` compression/quality arms
/// (`LosslessImageTranscoder.java:79-135`).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "quality is range-checked to 0..=100 before the u8 cast (LosslessImageTranscoder.java:105-111)"
)]
fn transcode_lossless(
    req: &EmbedRequest,
    ctx: &EmbedContext<'_>,
) -> Result<TranscodedAsset, EmbedTranscodeError> {
    let bytes = resolve_source_bytes(req, ctx)?;
    let compression = req
        .arg("compression")
        .is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let quality = req.arg("quality");
    if !compression {
        if quality.is_some() {
            return Err(EmbedTranscodeError::QualityRequiresCompression);
        }
        return transcode_png(&bytes)
            .map(TranscodedAsset::Lossless)
            .map_err(|e: ImageError| exception(e.to_string()));
    }
    let quality_u8 = match quality {
        Some(raw) => {
            let parsed: Result<f64, _> = raw.trim().parse();
            match parsed {
                Ok(value) if (0.0..=100.0).contains(&value) => value.round() as u8,
                _ => return Err(EmbedTranscodeError::InvalidQuality),
            }
        }
        None => 100,
    };
    transcode_lossless_compressed(&bytes, Some(quality_u8), true)
        .map(TranscodedAsset::Jpeg3)
        .map_err(|e: ImageError| exception(e.to_string()))
}
