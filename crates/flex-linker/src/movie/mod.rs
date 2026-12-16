//! FlexMovie-faithful SWF movie layout (blockers 3 + 10).
//!
//! Java map:
//!
//! - `flash.swf.MovieEncoder.export` → [`emit_movie`]: movie-level
//!   `FileAttributes` (HAS_METADATA iff metadata present) → `EnableTelemetry`
//!   (only when enabled — `TagEncoder` skips the disabled dummy) → `Metadata`
//!   → `EnableDebugger` (plus `DebugID` in Java; Ruffle has no writer for the
//!   uuid tag, so it stays a documented gap) → `ScriptLimits` → `SetBackgroundColor`
//!   → `ProductInfo` → per frame `FrameLabel?` → asset `Define*` refs →
//!   `DefineFont*` (symbol-bound fonts define in the references phase,
//!   before the exports tag) → `ExportAssets?` → `DoABC2`s →
//!   `SymbolClass` → `ShowFrame`.
//! - `SimpleMovie` ctor (`flex2.linker`) → [`FlexMovieConfig`] defaults
//!   (SWF version/size/rate/bgcolor/network/debug/lazy-init) plus the real
//!   Flex build stamps (`VersionInfo`: product 3 = Apache Flex, edition 6 =
//!   none, 4.16, build 20171115).
//! - `FlexMovie.prelink` loader-class chain → the caller partitions units
//!   into frames ([`FlexFrame`]; frame 1 = loader/bootstrap, frame 2 = app);
//!   `formatSymbolClassName` (`:` → `.`) is reused from [`crate::link`].
//! - `PostLink.merge(..., "frame" + (i + 1))` → one merged `DoABC2` per frame
//!   named `frameN` with `LAZY_INITIALIZE` (`flex2/tools/PostLink.java:123,139`);
//!   `optimize=false` keeps per-unit names instead — not modelled, the
//!   optimizer is blocker 1).
//! - `Metadata` RDF (`flash.swf.tags.Metadata`) → [`metadata_xml`] with a
//!   caller-controlled compile date so the volatile `<dc:date>` stays
//!   maskable (blocker 10); `ProductInfo.comilation_date` likewise.

use crate::link::format_symbol_class_name;

/// `ProductInfo.ABOBE_FLEX_PRODUCT` (sic, Java spelling) — Apache Flex.
pub const FLEX_PRODUCT_ID: u32 = 3;

/// `ProductInfo` edition 6 (`NO_EDITION` in `SimpleMovie`).
pub const FLEX_PRODUCT_EDITION: u32 = 6;

/// `VersionInfo.FLEX_MAJOR_VERSION`.
pub const FLEX_MAJOR_VERSION: u8 = 4;

/// `VersionInfo.FLEX_MINOR_VERSION`.
pub const FLEX_MINOR_VERSION: u8 = 16;

/// `VersionInfo.getBuild()` for the 4.16.1 reference (`version.properties`).
pub const FLEX_BUILD_NUMBER: u64 = 20_171_115;

/// `Configuration` default: max script recursion depth.
pub const DEFAULT_SCRIPT_RECURSION_LIMIT: u16 = 1000;

/// `Configuration` default: max script run time, seconds.
pub const DEFAULT_SCRIPT_TIME_LIMIT: u16 = 60;

/// `flex-config.xml` default `-swf-version` (`frameworks/flex-config.xml:28`):
/// the shipped config overrides the `DefaultsConfigurator.java:125` /
/// `Configuration.java:1829` fallback `14`.
pub const DEFAULT_SWF_VERSION: u8 = 38;

/// `SimpleMovie.NO_PASSWORD` dummy (`SDK-27210` — MD5 is long gone).
pub const NO_PASSWORD: &str = "NO-PASSWORD";

/// Movie-level layout knobs (the `SimpleMovie` ctor subset plus the volatile
/// stamps, all caller-controlled so tests can mask them).
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors the SimpleMovie ctor option flags (network, debug, telemetry, metadata, compress)"
)]
pub struct FlexMovieConfig {
    /// SWF version (`LinkerConfiguration.getSwfVersion()`).
    pub swf_version: u8,
    /// Stage width in pixels (`[SWF]` metadata overrides `Configuration.defaultWidth()`).
    pub width_px: u32,
    /// Stage height in pixels (`Configuration.defaultHeight()`; `[SWF]` metadata overrides).
    pub height_px: u32,
    /// Frames per second (`Configuration.defaultFrameRate()`).
    pub frame_rate: f32,
    /// `SetBackgroundColor` (`[SWF]` metadata or config default white).
    pub background: (u8, u8, u8),
    /// `FileAttributes.useNetwork` (set from configuration).
    pub use_network: bool,
    /// `EnableDebugger("NO-PASSWORD")` when true.
    pub debug: bool,
    /// `EnableTelemetry` (2 reserved bytes) when true; omitted when false
    /// (mirrors `TagEncoder`, which skips the disabled dummy).
    pub advanced_telemetry: bool,
    /// Emit the `Metadata` RDF tag with `HAS_METADATA`.
    pub metadata: bool,
    /// Compile date rendered into `<dc:date>`; `None` → today
    /// (`current_metadata_date`). Pass `Some` fixed text to mask volatility.
    pub metadata_date: Option<String>,
    /// Verbatim `Metadata` payload (e.g. a custom `<metadata>` config
    /// block); `None` renders the default Flex template ([`metadata_xml`]).
    pub metadata_xml: Option<String>,
    /// `ScriptLimits` override; `None` omits the tag (mirrors
    /// `scriptLimitsSet()`).
    pub script_limits: Option<(u16, u16)>,
    /// `ProductInfo.build_number`; defaults to [`FLEX_BUILD_NUMBER`].
    pub product_build: u64,
    /// `ProductInfo.compilation_date` (`System.currentTimeMillis()` in
    /// Java); `None` → now. Pass `Some` fixed millis to mask volatility.
    pub product_date: Option<u64>,
    /// Zlib (`CWS`) when true, uncompressed (`FWS`) when false.
    pub compress: bool,
    /// LZMA (`ZWS`) instead of Zlib when both this and
    /// `compress` are true (XFL publish `CompressionType`).
    pub lzma: bool,
}

impl Default for FlexMovieConfig {
    fn default() -> Self {
        Self {
            swf_version: DEFAULT_SWF_VERSION,
            // Shipped defaults (`DefaultsConfigurator.java:165-170`; field
            // defaults `Configuration.java:565,657-658` agree) — same rule as
            // `LinkConfig::default` (`crate::link::DEFAULT_STAGE_*`).
            width_px: crate::link::DEFAULT_STAGE_WIDTH,
            height_px: crate::link::DEFAULT_STAGE_HEIGHT,
            frame_rate: crate::link::DEFAULT_FRAME_RATE,
            background: crate::link::DEFAULT_BACKGROUND,
            use_network: true,
            debug: false,
            advanced_telemetry: false,
            metadata: true,
            metadata_date: None,
            metadata_xml: None,
            script_limits: Some((DEFAULT_SCRIPT_RECURSION_LIMIT, DEFAULT_SCRIPT_TIME_LIMIT)),
            product_build: FLEX_BUILD_NUMBER,
            product_date: None,
            compress: true,
            lzma: false,
        }
    }
}

/// One `ExportAssets` entry: character id → exported class name.
#[derive(Debug, Clone)]
pub struct FlexExport {
    pub id: u16,
    pub name: String,
}

/// One `SymbolClass` entry: character id → bound class name.
#[derive(Debug, Clone)]
pub struct FlexSymbol {
    pub id: u16,
    pub class_name: String,
}

/// One movie frame (mirrors `flash.swf.Frame` field order as walked by
/// `MovieEncoder`).
#[derive(Debug)]
pub struct FlexFrame<'a> {
    /// `Frame.label` (sanitized class name or the loader's
    /// `SystemManager` class).
    pub label: Option<String>,
    /// `FrameLabel.is_anchor` (preserve the parsed value).
    pub label_is_anchor: bool,
    /// Asset `Define*` tags in dependency order (`frame.getReferences()`).
    pub defines: Vec<swf::Tag<'a>>,
    /// `frame.exportIterator()` → single `ExportAssets` tag (`tag.name !=
    /// null` in `exportUnitOnFrame`; fonts are symbol-bound, not exported).
    pub exports: Vec<FlexExport>,
    /// `frame.fontsIterator()` → `DefineFont*` tags (written after the
    /// defines, before `ExportAssets`: symbol-bound fonts are already
    /// done by the references walk in `MovieEncoder`).
    pub fonts: Vec<swf::Tag<'a>>,
    /// Merged frame ABC name (`PostLink`: `frameN`).
    pub abc_name: String,
    /// Merged frame ABC payload (real merge is blocker 1; stubs for now).
    pub abc_data: Vec<u8>,
    /// Additional unmerged `DoABC2` tags after the main one, in export
    /// order (`(name, payload)`): debug compiles skip the PostLink merge
    /// and export every script's ABC under its own name instead.
    pub extra_abcs: Vec<(String, Vec<u8>)>,
    /// `DoABC2` lazy flag (`LAZY_INITIALIZE` for merged frame ABCs).
    pub abc_lazy: bool,
    /// `frame.symbolClass` bindings (character id → class).
    pub symbols: Vec<FlexSymbol>,
    /// Control tags after `SymbolClass` (`frame.controlTags` + `doActions`).
    pub control_tags: Vec<swf::Tag<'a>>,
}

impl FlexFrame<'_> {
    /// Single-frame app movie frame.
    #[must_use]
    pub fn app_frame(
        label: &str,
        abc_name: &str,
        abc_data: Vec<u8>,
        symbols: Vec<FlexSymbol>,
    ) -> Self {
        Self {
            label: Some(label.to_string()),
            label_is_anchor: false,
            defines: Vec::new(),
            exports: Vec::new(),
            fonts: Vec::new(),
            abc_name: abc_name.to_string(),
            abc_data,
            extra_abcs: Vec::new(),
            abc_lazy: true,
            symbols,
            control_tags: Vec::new(),
        }
    }
}

/// Whole-movie spec: config + ordered frames + the frame-1 root class.
#[derive(Debug)]
pub struct FlexMovieSpec<'a> {
    pub config: FlexMovieConfig,
    /// `Movie.topLevelClass`: emitted as the `id 0` `SymbolClass` link on
    /// frame 1 only (appended after frame symbols, mirroring `MovieEncoder`).
    pub top_level_class: Option<String>,
    pub frames: Vec<FlexFrame<'a>>,
}

/// Frame label for a class: the class name verbatim. SWF
/// `FrameLabel` is a free string (length-prefixed), so no scrubbing
/// is needed for validity; the reference scrubbed to
/// alphanumerics/`_` (`flex2/linker/FlexMovie.java:135`,
/// `className.replaceAll("[^A-Za-z0-9]", "_")`, in `buildFrames`)
/// as a Java-side shape only. All producers in this codebase
/// obtain labels through this function, and no consumer looks a
/// frame up by the scrubbed form, so verbatim labels preserve
/// behavior while keeping the class name readable.
#[must_use]
pub fn frame_label_for_class(class_name: &str) -> String {
    class_name.to_string()
}

/// Dotted-class convenience: `:` → `.`, then the verbatim label.
#[must_use]
pub fn frame_label_for_dotted(class_name: &str) -> String {
    frame_label_for_class(&format_symbol_class_name(class_name))
}

/// Merged per-frame ABC name: `"frame" + (i + 1)` for 0-based frame index
/// `i` (`flex2/tools/PostLink.java:123`, `merge(f.doABCs, ..., "frame" +
/// (i + 1))` in `PostLink.run(Movie)`).
#[must_use]
pub fn frame_abc_name(index: usize) -> String {
    format!("frame{}", index + 1)
}

/// The `Metadata` RDF template (`flash.swf.tags.Metadata`) with `{date}`
/// substituted into `<dc:date>`.
#[must_use]
pub fn metadata_xml(date: &str) -> String {
    format!(
        "<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1'><dc:format>application/x-shockwave-flash</dc:format><dc:title>Apache Flex Application</dc:title><dc:description>http://flex.apache.org/</dc:description><dc:publisher>Apache Software Foundation</dc:publisher><dc:creator>Apache Software Foundation</dc:creator><dc:language>en_US</dc:language><dc:date>{date}</dc:date></rdf:Description></rdf:RDF>"
    )
}

/// Today's date as `DateFormat.getDateInstance(MEDIUM, US)` renders it
/// (`Dec 10, 2026`): std-only days-to-civil, no date crate.
#[must_use]
pub fn current_metadata_date() -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs() / 86_400).unwrap_or(0));
    // Howard Hinnant's days-to-civil.
    let z = now + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!(
        "{} {}, {}",
        MONTHS[usize::try_from(m - 1).unwrap_or(0)],
        d,
        year
    )
}

/// Current time in millis since the epoch (`System.currentTimeMillis()`).
#[must_use]
pub fn current_product_date() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Fresh `DebugId` uuid for a debug SWF (Java `UUID.randomUUID()`; the
/// value is volatile by definition — comparators mask it — so a
/// time/pid-seeded splitmix stream is faithful enough).
#[must_use]
pub fn debug_id() -> [u8; 16] {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
    let mut state = nanos ^ (u64::from(std::process::id()) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    let mut out = [0u8; 16];
    for chunk in out.chunks_mut(8) {
        // splitmix64 step
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        chunk.copy_from_slice(&z.to_le_bytes()[..chunk.len()]);
    }
    out
}

mod emit;
pub mod registration;

pub use emit::emit_movie;
