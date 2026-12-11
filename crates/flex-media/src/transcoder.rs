//! Transcoder registry spike.
//!
//! Mirrors `flex2.compiler.media.*Transcoder` dispatch
//! (`AbstractTranscoder(mimeTypes, defineTag, cacheTags)` + `CompilerAPI`
//! MIME routing) and `fxg/FlexFXG2SWFTranscoder`.
//!
//! Documented pipeline order (plan §1.2): fonts → images → MP3 → SVG → FXG.
//! Each variant names the planned Rust crate; `transcode_stub` does no real
//! parsing — it only records which SWF tag family the linker should emit.

/// One media transcoder, in pipeline order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TranscoderKind {
    /// `FontTranscoder`: TTF/OTF/FONT/TTC/DFONT → `DefineFont3` (glyph) /
    /// `DefineFont4` (CFF, `embedAsCFF`). Planned crate: `ttf-parser` +
    /// `ab_glyph` (embed); `font-kit` only for system-font lookup.
    Font,
    /// `JPEGTranscoder extends ImageTranscoder`: `image/jpg`, `image/jpeg` →
    /// `DefineBitsJPEG2` wrapped in `DefineSprite`. Planned crate: `image`
    /// (`jpeg` feature, `default-features = false`).
    Jpeg,
    /// `LosslessImageTranscoder extends ImageTranscoder`: `image/gif`,
    /// `image/png` (converts toward JPEG then `DefineBitsJPEG3` path) →
    /// `DefineSprite`. Planned crate: `image` (`png` feature).
    LosslessImage,
    /// `SoundTranscoder`: `audio/mpeg` (MP3 only, `format=2`, 2-byte skip
    /// header) → `DefineSound`. **Decided: `nanomp3` 0.2** (see
    /// `docs/workflow/spike-media-mp3.md`); `id3` crate not needed
    /// (`nanomp3::strip_tags` covers ID3v2/ID3v1/APEv2).
    Mp3Sound,
    /// `SVGTranscoder`: `image/svg`, `image/svg-xml` → `DefineSprite` via
    /// Batik `SpriteTranscoder`. Planned crate: `usvg` (parse+simplify);
    /// `resvg`/`tiny-skia` only if raster needed. SVG Tiny 1.2 unsupported,
    /// animations out; `SpriteGraphics2D` bridge has no direct equivalent.
    Svg,
    /// `fxg/FlexFXG2SWFTranscoder extends FXG2SWFTranscoder` (+ `FXGCompiler`,
    /// `fxgutils` 144-file DOM): `text/fxg` → `DefineSprite` + `SymbolClass`
    /// + generated AS3 (`RichText` wrappers, alpha/luminosity masks and
    ///   PixelBender blend modes).
    ///
    /// No Rust candidate in plan — hand port (SAX handlers per FXG version,
    /// `Type/Text/Shape/ImageHelper` builders).
    Fxg,
    /// `MovieTranscoder`: `application/x-shockwave-flash` → wraps SWF
    /// (`RootSpriteBuilder`/`HeaderSnarfer` over `TagHandler`).
    Movie,
    /// `XMLTranscoder` (`text/xml`) / `DataTranscoder`
    /// (`application/octet-stream`): AS3 wrapper / `ByteArray` embed, no
    /// `DefineTag` of their own.
    Data,
    /// `PBJTranscoder` (`application/x-pbj`): `ByteArray` + `Shader` asset.
    Pbj,
    /// `SkinTranscoder` (pseudo-mime `skin`): skin class wiring.
    Skin,
}

/// Pipeline order for the spike: fonts → images → MP3 → SVG → FXG,
/// then passthrough kinds. Mirrors the order transcoders are consulted
/// for `@Embed` / `[Embed]` MIME routing in `CompilerAPI`.
pub const TRANSCODER_ORDER: &[TranscoderKind] = &[
    TranscoderKind::Font,
    TranscoderKind::Jpeg,
    TranscoderKind::LosslessImage,
    TranscoderKind::Mp3Sound,
    TranscoderKind::Svg,
    TranscoderKind::Fxg,
    TranscoderKind::Movie,
    TranscoderKind::Data,
    TranscoderKind::Pbj,
    TranscoderKind::Skin,
];

impl TranscoderKind {
    /// MIME types handled (mirrors `MimeMappings` + the transcoder ctor
    /// args; the font list matches `FontTranscoder`'s
    /// `application/x-font*` registrations).
    #[must_use]
    pub fn mime_types(&self) -> &'static [&'static str] {
        match self {
            Self::Font => &[
                "application/x-font",
                "application/x-font-truetype",
                "application/x-font-opentype",
                "application/x-font-ttc",
                "application/x-dfont",
            ],
            Self::Jpeg => &["image/jpg", "image/jpeg"],
            Self::LosslessImage => &["image/gif", "image/png"],
            Self::Mp3Sound => &["audio/mpeg"],
            Self::Svg => &["image/svg", "image/svg-xml"],
            Self::Fxg => &["text/fxg"],
            Self::Movie => &["application/x-shockwave-flash"],
            Self::Data => &["text/xml", "application/octet-stream"],
            Self::Pbj => &["application/x-pbj"],
            Self::Skin => &["skin"],
        }
    }

    /// Planned Rust crate per plan §1.2 (informational, not a dependency yet).
    #[must_use]
    pub fn planned_crate(&self) -> &'static str {
        match self {
            Self::Font => "ttf-parser + ab_glyph (font-kit for system lookup)",
            Self::Jpeg | Self::LosslessImage => "image 0.25 (jpeg/png features)",
            Self::Mp3Sound => "nanomp3 0.2 (decided; symphonia rejected, see spike-media-mp3.md)",
            Self::Svg => "usvg 0.51 (resvg/tiny-skia only if raster needed)",
            Self::Fxg => "hand port (no candidate; flex-media vs flex-fxg TBD)",
            Self::Movie | Self::Data | Self::Pbj | Self::Skin => "hand port (no codec crate)",
        }
    }

    /// SWF tag family the transcoder emits (spike hint for the linker).
    ///
    /// Corrected per the `ImageTranscoder` survey (`spike-media-image.md`
    /// §1): the *default* bitmap path emits the bare `DefineBits` tag —
    /// the `DefineSprite` wrapper appears only for the scale-9
    /// (`buildSlicedSprite`) and `smoothing` (`buildSmoothingSprite`)
    /// attribute paths.
    #[must_use]
    pub fn output_tag(&self) -> &'static str {
        match self {
            Self::Font => "DefineFont3 / DefineFont4",
            Self::Jpeg => "DefineBitsJPEG2",
            Self::LosslessImage => "DefineBitsLossless2 (DefineBitsJPEG3 when compression=true)",
            Self::Mp3Sound => "DefineSound",
            Self::Svg | Self::Fxg | Self::Movie => "DefineSprite (+ SymbolClass for FXG)",
            Self::Data | Self::Pbj | Self::Skin => "DefineBinaryData / ByteArray (no DefineTag)",
        }
    }

    /// Runtime class the transcoder associates with the emitted tag
    /// (`getAssociatedClass`: `BitmapAsset` for bitmaps, `ByteArrayAsset`
    /// for raw data, `SoundAsset` for sounds; fonts/sprites generate a
    /// per-embed subclass named by `[Embed]`).
    #[must_use]
    pub fn associated_class(&self) -> &'static str {
        match self {
            Self::Font => "generated Font subclass (per-Embed)",
            Self::Jpeg | Self::LosslessImage => "mx.core.BitmapAsset",
            Self::Mp3Sound => "mx.core.SoundAsset",
            Self::Svg | Self::Fxg | Self::Movie => "generated Sprite subclass (per-Embed)",
            Self::Data | Self::Pbj => "ByteArrayAsset",
            Self::Skin => "generated Skin subclass (per-Embed)",
        }
    }

    /// Route a MIME type to its transcoder (case-insensitive).
    #[must_use]
    pub fn for_mime(mime: &str) -> Option<Self> {
        TRANSCODER_ORDER
            .iter()
            .copied()
            .find(|k| k.mime_types().iter().any(|m| m.eq_ignore_ascii_case(mime)))
    }

    /// Spike transcode: no real parsing — return the SWF tag-family hint the
    /// linker should emit for `bytes` of this kind (see [`TranscoderKind::output_tag`]).
    /// Real work (per plan §1.2: `ttf-parser`/`image`/`nanomp3`/`usvg`/hand
    /// port) is a documented gap.
    #[must_use]
    pub fn transcode_stub(&self, _bytes: &[u8]) -> &'static str {
        self.output_tag()
    }
}
