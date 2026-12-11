//! `link::types`: split from `link.rs`.

/// Linker configuration subset (mirrors the `SimpleMovie` ctor reads of
/// `LinkerConfiguration`: size, framerate, version, bgcolor, debug, network,
/// lazy-init, root/main definition).
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors the LinkerConfiguration/LinkerAPI option flags (debug, network, lazy-init, compress)"
)]
pub struct LinkConfig {
    pub swf_version: u8,
    pub width: u32,
    pub height: u32,
    pub frame_rate: f32,
    pub background: (u8, u8, u8),
    pub root_class: String,
    pub debug: bool,
    pub use_network: bool,
    pub lazy_init: bool,
    pub compress: bool,
    /// `ProductInfo.build_number` (mirrors `VersionInfo.getBuild()` of the
    /// SDK whose SWCs are linked; the reference stamps `20171115`).
    /// Fixed-size field: no SWF size effect.
    pub product_build: u64,
    /// SWF `Metadata` tag payload (the reference renders the
    /// `<metadata>` block of `flex-config.xml` plus `<dc:date>` and sets
    /// `FileAttributes.hasMetadata`). `None` emits no tag (spike shape).
    pub metadata_xml: Option<String>,
    /// `(max_recursion_depth, timeout)` for the `ScriptLimits` tag
    /// (reference defaults `1000`/`60`). `None` emits no tag.
    pub script_limits: Option<(u16, u16)>,
}

impl Default for LinkConfig {
    fn default() -> Self {
        Self {
            // Corpus mode is v14, but the spike fixture targets v10 (widely
            // loadable, matches the old `fixture_swf_bytes` default).
            swf_version: 10,
            width: 550,
            height: 400,
            frame_rate: 24.0,
            background: (0xFF, 0xFF, 0xFF),
            root_class: "Main".to_string(),
            debug: false,
            use_network: false,
            lazy_init: false,
            compress: true,
            product_build: 20_171_115,
            metadata_xml: None,
            script_limits: None,
        }
    }
}

/// One compilation unit's linkable surface (mirrors the fields `SimpleMovie`
/// / `CULinkable` actually read: source name, top-level definitions,
/// inheritance deps, full reference set, ABC bytes, root flag).
#[derive(Debug, Clone)]
pub struct LinkUnit {
    /// Source name (mirrors `Source.getName()`; `NameFormatter` input).
    pub name: String,
    /// Top-level definitions (mirrors `CompilationUnit.topLevelDefinitions`).
    pub definitions: Vec<String>,
    /// Inheritance deps (the only edges topo-sorted here).
    pub inherits: Vec<String>,
    /// Full reference set checked against units + SWC group (mirrors the
    /// `DependencyWalker` unresolved set at spike fidelity).
    pub references: Vec<String>,
    /// ABC payload (`CompilationUnit.getByteCodes()`); empty → replaced by
    /// [`minimal_abc_bytes`] so the SWF stays parseable.
    pub abc: Vec<u8>,
    /// Root unit (emitted last in [`link_console`], eager ABC in [`link`]).
    pub is_root: bool,
    /// Movie assets the unit registers (`CompilationUnit.getAssets()`):
    /// transcoded and bound to their class names with the asset block. Empty
    /// for units that carry no assets.
    pub embeds: Vec<EmbedAsset>,
}

impl LinkUnit {
    #[must_use]
    pub fn new(name: &str, definitions: &[&str], abc: Vec<u8>, is_root: bool) -> Self {
        Self {
            name: name.to_string(),
            definitions: definitions
                .iter()
                .map(std::string::ToString::to_string)
                .collect(),
            inherits: Vec::new(),
            references: Vec::new(),
            abc,
            is_root,
            embeds: Vec::new(),
        }
    }
}

/// One `[Embed]` asset's linkable surface: the class the MXML/AS3 side
/// refers to, plus the source bytes and the transcode options that pick
/// the `Define*` tag family.
///
/// Mirrors `flex2.compiler.media.*Transcoder.doTranscode` inputs (MIME +
/// source + embed args) collapsed to one struct; the linker assigns the
/// character id and emits the `Define*` tag + `SymbolClass` entry (the
/// `AssetInfo` map: `frame.addSymbol` / `addExport`).
#[derive(Debug, Clone)]
pub struct EmbedAsset {
    /// Class name bound via `SymbolClass` (`.`-folded on emission, like
    /// the root class). E.g. `assets.Logo`, `MyFont`, `mx.core.BitmapAsset`
    /// subclasses generated per embed.
    pub class_name: String,
    /// Which transcoder digests `bytes`.
    pub kind: AssetKind,
    /// Raw source bytes (file on disk / SWC-symlinked / in-memory).
    pub bytes: Vec<u8>,
    /// Whether the asset gets an `ExportAssets` entry. The reference exports
    /// FXG views and CSS-side embeds, but not application `[Embed]` variables
    /// (measured on `cm-v-img-00`); those clear this flag.
    pub exported: bool,
}

/// Transcoder selection + per-kind embed args for [`EmbedAsset`].
///
/// MIME routing mirrors `TranscoderKind::for_mime`; the variants carry the
/// args Java reads from the `[Embed]` metadata (`unicodeRange`,
/// `compression`/`quality`, `scale9Grid`, `smoothing`, `sourceList` index
/// via `face_index`).
#[derive(Debug, Clone)]
pub enum AssetKind {
    /// `FontTranscoder`: TTF/OTF/TTC → `DefineFont2`/`DefineFont3`.
    /// `define_font4_passthrough` emits the verbatim `CFF ` table as
    /// `DefineFont4.data` instead (Java never builds it — decode only —
    /// so there is no lowering to mirror).
    Font {
        face_index: u32,
        unicode_range: Option<String>,
        full_charset: bool,
        define_font3: bool,
        define_font4_passthrough: bool,
    },
    /// `JPEGTranscoder`: verbatim `DefineBitsJPEG2`. `scale9` / `smoothing`
    /// wrap the bits in a sprite like `buildSlicedSprite` /
    /// `buildSmoothingSprite` (same as PNG).
    Jpeg {
        scale9: Option<(f32, f32, f32, f32)>,
        smoothing: bool,
    },
    /// `LosslessImageTranscoder`: `DefineBitsLossless2`, or
    /// `DefineBitsJPEG3` when `compress` (Java `compression=true`;
    /// `quality` without it is `QualityRequiresCompression`).
    /// `scale9` / `smoothing` wrap the bits in a sprite like
    /// `buildSlicedSprite` / `buildSmoothingSprite`.
    Png {
        compress: bool,
        quality: Option<u8>,
        scale9: Option<(f32, f32, f32, f32)>,
        smoothing: bool,
    },
    /// `SoundTranscoder` (`audio/mpeg`): `DefineSound` (`format=2`,
    /// 2-byte skip header + stripped payload).
    Mp3,
    /// `SVGTranscoder`: `DefineSprite(framecount = 1)` of `DefineShape3` +
    /// `PlaceObject` (+ `DefineBits*` for embedded rasters). Clip-path and
    /// mask geometry lower to `clipDepth` layers (see `flex_media::svg`).
    Svg,
    /// `PBJTranscoder` (`application/x-pbj`): the PixelBender bytecode file
    /// rides verbatim into `DefineBinaryData` (magic-validated), exported
    /// under the generated `Shader` subclass name.
    Pbj,
    /// `FlexFXG2SWFTranscoder` (`text/fxg`): `DefineSprite(framecount = 1)`
    /// of `DefineShape` + `PlaceObject`; `Library/Definition` art inlines
    /// at the use transform (see `flex_media::fxg`). `images` carries the
    /// `BitmapFill` sources the document names (`(source key, PNG bytes)`).
    Fxg { images: Vec<(String, Vec<u8>)> },
    /// `MovieTranscoder` symbol extraction (`Embed(source="Assets.swf",
    /// symbol="...")`): verbatim closure copy of one exported symbol from
    /// a source SWF. `ExportAssets` carries `symbol`; `SymbolClass` carries
    /// `class_name` (see `flex_media::swf_symbol`).
    SwfSymbol {
        /// Export name inside the source SWF (e.g.
        /// `mx.skins.cursor.BusyCursor`, `__brokenImage`).
        symbol: String,
    },
    /// `XMLTranscoder` / `DataTranscoder` / `PBJTranscoder`:
    /// `DefineBinaryData` (`ByteArrayAsset`, no `DefineTag` of its own).
    Binary,
}

impl EmbedAsset {
    #[must_use]
    pub fn new(class_name: &str, kind: AssetKind, bytes: Vec<u8>) -> Self {
        Self {
            class_name: class_name.to_string(),
            kind,
            bytes,
            exported: true,
        }
    }

    /// Drop the `ExportAssets` entry for this asset (application `[Embed]`
    /// variables; see [`EmbedAsset::exported`]).
    #[must_use]
    pub fn unexported(mut self) -> Self {
        self.exported = false;
        self
    }
}

/// Linker-side failure to transcode an embed source.
#[derive(Debug)]
pub enum AssetError {
    /// Media-layer rejection with the asset's class name for context.
    Transcode { class_name: String, message: String },
}

impl std::fmt::Display for AssetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Transcode {
                class_name,
                message,
            } => {
                write!(f, "embed {class_name}: {message}")
            }
        }
    }
}

impl std::error::Error for AssetError {}

/// Post-link hook (mirrors `flex2.linker.PostLink`: `run(Movie)` /
/// `run(ConsoleApplication)` — optimizer/version stamps, RSL/FRM wiring,
/// font snapshot). Spike: runs on the finished bytes; default is a no-op.
pub trait PostLink {
    fn name(&self) -> &'static str;
    fn run(&self, _swf_bytes: &mut Vec<u8>) {}
}

/// No-op post-link (placeholder for optimizer/RSL/FRM/font passes).
#[derive(Debug, Default)]
pub struct NoopPostLink;

impl PostLink for NoopPostLink {
    fn name(&self) -> &'static str {
        "noop"
    }
}

/// Link failure (mirrors `LinkerException`: undefined symbol, cycle →
/// `LinkingFailed`).
#[derive(Debug)]
pub enum LinkError {
    UndefinedSymbol(String),
    Cycle(String),
    DuplicateSymbol(String),
    Framework(crate::FrameworkError),
    Asset(AssetError),
    Swf(swf::error::Error),
}

impl std::fmt::Display for LinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UndefinedSymbol(s) => write!(f, "undefined symbol: {s}"),
            Self::Cycle(s) => write!(f, "dependency cycle: {s}"),
            Self::DuplicateSymbol(s) => write!(f, "duplicate symbol: {s}"),
            Self::Framework(e) => write!(f, "framework link error: {e}"),
            Self::Asset(e) => write!(f, "asset error: {e}"),
            Self::Swf(e) => write!(f, "swf error: {e}"),
        }
    }
}

impl std::error::Error for LinkError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Swf(e) => Some(e),
            Self::Asset(e) => Some(e),
            Self::Framework(e) => Some(e),
            _ => None,
        }
    }
}

impl From<crate::FrameworkError> for LinkError {
    fn from(e: crate::FrameworkError) -> Self {
        Self::Framework(e)
    }
}

impl From<swf::error::Error> for LinkError {
    fn from(e: swf::error::Error) -> Self {
        Self::Swf(e)
    }
}

/// `:` → `.` (mirrors `SimpleMovie.formatSymbolClassName`; `SymbolClass`
/// wants dotted names).
#[must_use]
pub fn format_symbol_class_name(class_name: &str) -> String {
    class_name.replace(':', ".")
}

/// Minimal placeholder ABC: `minor(16) + major(46)` + empty constant pool /
/// method / metadata / instance / class / script / body counts, via the
/// Ruffle AVM2 writer. Parses cleanly; carries no traits or code.
#[must_use]
pub fn minimal_abc_bytes() -> Vec<u8> {
    use swf::avm2::types::{AbcFile, ConstantPool};
    let abc = AbcFile {
        minor_version: 16,
        major_version: 46,
        constant_pool: ConstantPool {
            ints: vec![],
            uints: vec![],
            doubles: vec![],
            strings: vec![],
            namespaces: vec![],
            namespace_sets: vec![],
            multinames: vec![],
        },
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        method_bodies: vec![],
    };
    let mut buf = Vec::new();
    #[allow(clippy::expect_used, reason = "writing to a Vec cannot fail")]
    swf::avm2::write::Writer::new(&mut buf)
        .write(abc)
        .expect("empty ABC must encode");
    buf
}
