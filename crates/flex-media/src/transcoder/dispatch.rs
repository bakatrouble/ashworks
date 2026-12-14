//! Unified `[Embed]` dispatch (`EmbedUtil.transcode`).
//!
//! Java map: `modules/compiler/src/java/flex2/compiler/as3/
//! EmbedUtil.java` — outer `transcode` (`:46-149`) builds the path
//! context and caches assets; the private worker (`:160-262`)
//! infers the MIME type (explicit `mimeType`, else the `source`
//! extension via `MimeMappings.getMimeType`, else `skin` for
//! `skinClass`, `:202-222`), fails `UnrecognizedExtension`
//! (`:212-216`) / `NoMatchingTranscoder` (`:224-229`), inserts
//! `exportSymbol = className` when neither `symbol` nor
//! `exportSymbol` is present (`:232-236`), and delegates to the
//! first transcoder whose `isSupported(mimeType)` matches
//! (`getTranscoder`, `:264-276`). `AbstractTranscoder.transcode`
//! (`AbstractTranscoder.java:96-112`) then rejects unsupported
//! attributes before `doTranscode`.
//!
//! The Java `PathResolver` context and `SymbolTable` arrive here as
//! [`EmbedContext`] closures (byte resolution + skin-source lookup,
//! the `AbstractTranscoder.resolveSource` /
//! `SkinTranscoder.doTranscode` seams). Registered transcoders are
//! `WebTierAPI.getTranscoders` (`WebTierAPI.java:241-250`); `text/fxg`
//! has no `@Embed` registration there, but the port's linker already
//! routes FXG embeds, so dispatch keeps `Fxg` reachable and names the
//! divergence here rather than silently dropping the kind.

use super::TranscoderKind;
use crate::fxg::{FlexResourceResolver, FxgSymbolClass};
use crate::image::{Jpeg3Asset, JpegAsset, LosslessAsset};
use crate::mp3::Mp3SoundInfo;
use crate::svg::SvgSprite;

/// Pseudo-MIME for skin embeds (`MimeMappings.SKIN`,
/// `MimeMappings.java:51`).
pub const SKIN_MIME: &str = "skin";

/// One `[Embed]` request: the Java `args` map plus the generated
/// class name (`EmbedUtil.transcode(..., className, args, ...)`).
#[derive(Debug, Clone, Default)]
pub struct EmbedRequest {
    /// Generated asset class name (`EmbedUtil.java:48`).
    pub class_name: String,
    /// Explicit `mimeType` arg, when present.
    pub mime_type: Option<String>,
    /// `source` arg with any `#symbol` already split off (the
    /// `EmbedEvaluator` normalization; `symbol` carries the suffix).
    pub source: Option<String>,
    /// `skinClass` arg, when present.
    pub skin_class: Option<String>,
    /// `symbol` arg / `#symbol` suffix (`Transcoder.SYMBOL`).
    pub symbol: Option<String>,
    /// `exportSymbol` arg (`Transcoder.NEWNAME`).
    pub export_symbol: Option<String>,
    /// Ordered embed params as authored (the Java `Map` contents),
    /// consulted by the `AbstractTranscoder` attribute gate and the
    /// per-kind parameter reads.
    pub attributes: Vec<(String, String)>,
    /// `generateCode` (`EmbedUtil.java:49`): skin embeds require it
    /// (`SkinTranscoder.java:79-82`).
    pub generate_code: bool,
}

impl EmbedRequest {
    /// Build a request from the ordered `[Embed]` params, deriving
    /// the dedicated fields from `source`/`mimeType`/`skinClass`/
    /// `symbol`/`exportSymbol` entries (first occurrence wins, like
    /// the Java map reads).
    #[must_use]
    pub fn from_attributes(
        class_name: impl Into<String>,
        attributes: Vec<(String, String)>,
    ) -> Self {
        let pick = |key: &str| {
            attributes
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        Self {
            class_name: class_name.into(),
            mime_type: pick("mimeType"),
            source: pick("source"),
            skin_class: pick("skinClass"),
            symbol: pick("symbol"),
            export_symbol: pick("exportSymbol"),
            attributes,
            generate_code: true,
        }
    }

    /// First value for `key` among the authored params.
    #[must_use]
    pub fn arg(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// Resolution seams the Java `PathResolver`/`SymbolTable` provide.
pub struct EmbedContext<'a> {
    /// `PathResolver.resolve` (`AbstractTranscoder.java:156-172`) as
    /// byte lookup: `Some(bytes)` when the source resolves locally.
    pub resolve: &'a dyn Fn(&str) -> Option<Vec<u8>>,
    /// `SymbolTable.findSourceByQName` for the skin class
    /// (`SkinTranscoder.java:67`): dot or colon form both accepted.
    pub find_skin_source: &'a dyn Fn(&str) -> bool,
    /// FXG external-resource resolver (`FlexResourceResolver`,
    /// `FlexResourceResolver.java:35-77`); `None` gates FXG bitmaps.
    pub fxg_resolver: Option<&'a FlexResourceResolver>,
}

/// Transcoder failures with the reference messages
/// (`compiler_en.properties:44-80`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EmbedTranscodeError {
    /// `TranscoderException.UnrecognizedExtension` (`:46`).
    #[error("'{request}' does not have a recognized extension, and a mimeType was not provided")]
    UnrecognizedExtension {
        /// Request string (`formatTranscodeRequest` = the source).
        request: String,
    },
    /// `TranscoderException.NoMatchingTranscoder` (`:47`).
    #[error("no transcoder registered for mimeType '{}'", .mime.as_deref().unwrap_or("null"))]
    NoMatchingTranscoder {
        /// MIME type that matched no registration.
        mime: Option<String>,
    },
    /// `AbstractTranscoder.UnsupportedAttribute` (`:49`).
    #[error("transcoding parameter '{attribute}' is not supported by '{class_name}'")]
    UnsupportedAttribute {
        /// Offending attribute name.
        attribute: String,
        /// Java transcoder class name.
        class_name: String,
    },
    /// `AbstractTranscoder.UnableToResolve` (`:50`).
    #[error("unable to resolve '{path}' for transcoding")]
    UnableToResolve {
        /// Unresolved source path.
        path: String,
    },
    /// `AbstractTranscoder.MissingSource` (`:52`).
    #[error("no source provided to transcode")]
    MissingSource,
    /// `AbstractTranscoder.ExceptionWhileTranscoding` (`:56`).
    #[error("exception during transcoding: {message}")]
    ExceptionWhileTranscoding {
        /// Wrapped exception message.
        message: String,
    },
    /// `AbstractTranscoder.EmbedRequiresCodegen` (`:57`).
    #[error("'{origin}' results in generated code, cannot use existing class '{class_name}'")]
    EmbedRequiresCodegen {
        /// `original` arg (`SkinTranscoder.java:81`).
        origin: String,
        /// Generated class name.
        class_name: String,
    },
    /// `FontTranscoder.BadParameters` (`:60`).
    #[error(
        "font transcoding requires you to specify 'fontName' and one of 'source', 'systemFont', or 'sourceList'"
    )]
    BadParameters,
    /// `FontTranscoder.BadFlashType` (`:61`).
    #[error("flashType must be true or false.")]
    BadFlashType,
    /// `FontTranscoder.BadAdvancedAntiAliasing` (`:62`).
    #[error("advancedAntiAliasing must be true or false.")]
    BadAdvancedAntiAliasing,
    /// `FontTranscoder.InvalidUnicodeRangeException` (`:63`).
    #[error("invalid Unicode range '{range}'")]
    InvalidUnicodeRange {
        /// Offending (uppercased) range element.
        range: String,
    },
    /// `FontTranscoder.UnableToBuildFont` (`:64`).
    #[error("unable to build font '{font_name}'")]
    UnableToBuildFont {
        /// Font alias.
        font_name: String,
    },
    /// `SkinTranscoder.SkinClassNotFound` (`:77`).
    #[error("class for skin '{class_name}' not found")]
    SkinClassNotFound {
        /// Missing skin class name as authored.
        class_name: String,
    },
    /// `LosslessImageTranscoder.InvalidQuality` (`:67`).
    #[error("Quality must be a double between 0 and 100.")]
    InvalidQuality,
    /// `LosslessImageTranscoder.QualityRequiresCompression` (`:68`).
    #[error("Quality requires compress=\"true\".")]
    QualityRequiresCompression,
}

/// Extension → MIME type (`MimeMappings.findMimeType`,
/// `MimeMappings.java:197-229`, table `:57-77`): case-insensitive
/// suffix match, and the name must be longer than the extension.
#[must_use]
pub fn mime_for_source(source: &str) -> Option<&'static str> {
    const TABLE: &[(&str, &str)] = &[
        (".mxml", "text/mxml"),
        (".as", "text/as"),
        (".fxg", "text/fxg"),
        (".abc", "application/x-actionscript-bytecode"),
        (".css", "text/css"),
        (".properties", "text/properties"),
        (".jpg", "image/jpeg"),
        (".jpeg", "image/jpeg"),
        (".png", "image/png"),
        (".gif", "image/gif"),
        (".svg", "image/svg"),
        (".svgz", "image/svg"),
        (".mp3", "audio/mpeg"),
        (".swf", "application/x-shockwave-flash"),
        (".xml", "text/xml"),
        (".ttf", "application/x-font-truetype"),
        (".ttc", "application/x-font-truetype-collection"),
        (".otf", "application/x-font-opentype"),
        (".dfont", "application/x-dfont"),
        (".pbj", "application/x-pbj"),
        (".tiff", "image/tiff"),
        (".tif", "image/tiff"),
    ];
    TABLE
        .iter()
        .find(|(ext, _)| {
            source.len() > ext.len() && source[source.len() - ext.len()..].eq_ignore_ascii_case(ext)
        })
        .map(|(_, mime)| *mime)
}

/// Routing result (`EmbedUtil.java:202-236`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutedEmbed {
    /// Matched transcoder kind.
    pub kind: TranscoderKind,
    /// Effective MIME type.
    pub mime_type: String,
    /// Effective `exportSymbol` after the `NEWNAME` insertion
    /// (`:232-236`); `None` when `symbol`/`exportSymbol` was given.
    pub export_symbol: Option<String>,
}

/// MIME inference + transcoder selection + `NEWNAME` insertion
/// (`EmbedUtil.java:202-240`).
pub fn route_embed(
    mime_type: Option<&str>,
    source: Option<&str>,
    skin_class: Option<&str>,
    symbol: Option<&str>,
    export_symbol: Option<&str>,
    class_name: &str,
) -> Result<RoutedEmbed, EmbedTranscodeError> {
    let explicit = mime_type.filter(|m| !m.is_empty());
    let mime: String = if let Some(mime) = explicit {
        mime.to_string()
    } else if let Some(mime) = source.and_then(mime_for_source) {
        mime.to_string()
    } else if let Some(source) = source {
        return Err(EmbedTranscodeError::UnrecognizedExtension {
            request: source.to_string(),
        });
    } else if skin_class.is_some() {
        SKIN_MIME.to_string()
    } else {
        return Err(EmbedTranscodeError::NoMatchingTranscoder { mime: None });
    };
    let Some(kind) = TranscoderKind::for_mime(&mime) else {
        return Err(EmbedTranscodeError::NoMatchingTranscoder { mime: Some(mime) });
    };
    let export_symbol = if symbol.is_none() && export_symbol.is_none() {
        Some(class_name.to_string())
    } else {
        export_symbol.map(str::to_string)
    };
    Ok(RoutedEmbed {
        kind,
        mime_type: mime,
        export_symbol,
    })
}

/// Transcoded payload per kind (the Java `TranscodingResults`
/// `defineTag`/`generatedCode` pair, `Transcoder.java:72-87`, in
/// port payload types).
#[derive(Debug)]
pub enum TranscodedAsset {
    /// `FontTranscoder` → `DefineFont3` glyph set.
    Font(crate::font::FontTranscode),
    /// `JPEGTranscoder` → `DefineBitsJPEG2` payload.
    Jpeg(JpegAsset),
    /// `LosslessImageTranscoder` (plain) → `DefineBitsLossless2`.
    Lossless(LosslessAsset),
    /// `LosslessImageTranscoder` (`compression=true`) → `DefineBitsJPEG3`.
    Jpeg3(Jpeg3Asset),
    /// `SoundTranscoder` → `DefineSound` (info + stripped payload).
    Sound {
        /// Sample format info.
        info: Mp3SoundInfo,
        /// `DefineSound` data (`define_sound_data` wrapped).
        data: Vec<u8>,
    },
    /// `SVGTranscoder` → classified sprite (text gate inside).
    Svg(SvgSprite),
    /// FXG → symbol class (`FlexFXG2SWFTranscoder.transcode`).
    Fxg(FxgSymbolClass),
    /// `MovieTranscoder`: source bytes, optionally symbol-validated
    /// (`extractDefineTag`, `MovieTranscoder.java`) for the caller.
    Movie {
        /// Source SWF bytes.
        bytes: Vec<u8>,
        /// Requested export symbol, when given.
        symbol: Option<String>,
    },
    /// `DataTranscoder`/`XMLTranscoder`/`PBJTranscoder`: verbatim
    /// bytes, no define tag of their own.
    Binary(Vec<u8>),
    /// `SkinTranscoder`: validated skin class; the generated
    /// subclass source stays with the AS3 embed pass that owns the
    /// `SkinClass.vm` template port.
    Skin {
        /// Skin class name as authored.
        skin_class: String,
    },
}

/// Unified dispatch outcome (`EmbedUtil.transcode` result).
#[derive(Debug)]
pub struct DispatchOutcome {
    /// Routed transcoder kind.
    pub kind: TranscoderKind,
    /// Effective MIME type.
    pub mime_type: String,
    /// Effective `exportSymbol` (`EmbedUtil.java:232-236`).
    pub export_symbol: Option<String>,
    /// Transcoded payload.
    pub asset: TranscodedAsset,
    /// Per-location `ExceptionWhileTranscoding` messages Java logs
    /// before a later location succeeds
    /// (`FontTranscoder.java:278-299`); empty on clean paths.
    pub logged: Vec<String>,
}
