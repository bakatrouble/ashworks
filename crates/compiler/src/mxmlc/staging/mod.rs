//! Blocker-7 staging: `-source-path` / `-locale` / `-theme` / RSL /
//! namespace-manifest plumbing for single-file compiles.
//!
//! Java counterparts: `Mxmlc` source-path setup (`SourcePath(classPath,
//! targetFile, …)` — the target's parent dir first, then the expanded
//! `-source-path` entries), `CompilerConfiguration.expandLocaleToken`
//! (`{locale}` in source-path and library-path), `ResourceBundlePath`
//! (locale `.properties` dirs — directory side only; the `I18n` compiler
//! slot is sibling-owned, so bundles are never staged as roots),
//! `NamespacesConfiguration` + `ManifestParser` (uri → manifest →
//! component-class mapping), `<theme><filename>` staging, and
//! `<runtime-shared-library-path>` with `static-link-runtime-shared-libraries`
//! (default true: RSL SWCs link statically like library-path entries).
//!
//! Single-file behavior is unchanged: with an empty `-source-path` the
//! directories are just `[target-parent]` (the reference resolution),
//! `{locale}` expands over the configured
//! locales (default `en_US`), and the default Spark theme + RSL entries all
//! resolve inside `${flexlib}`. The new capability is multi-file projects:
//! package-form namespaces (`comps.*`), manifest-mapped components, sibling
//! `.as`/`.mxml` files beyond the target dir, and locale RB SWCs all flow
//! into the driver instead of stopping at the target's parent.
//!
//! Explicitly unsupported (noted, not hidden):
//! - Dynamic RSLs without a loader frame (single-frame targets): the
//!   reference warns (`MissingFactoryClassInFrameMetadata`) and links
//!   without the runtime list, which is what the pipeline does.
//! - `{playerglobalHome}` / `{targetPlayerMajorVersion/MinorVersion}`
//!   tokens: library-path-only, left verbatim (entries are resolved by
//!   probing the flexlib tree instead).

// ---------------------------------------------------------------------------
// Layered `<flex-config.xml>` extras (hand-rolled scan; the covered
// `flex-config` subset ignores these sections, and that crate is
// sibling-owned, so the CLI reads them itself — no new XML crate).
// ---------------------------------------------------------------------------

/// One `<runtime-shared-library-path>` entry: the compile-time SWC plus the
/// RSL URL(s) it loads at runtime when not statically linked.
use crate::mxmlc::movie::metadata::MetadataConfig;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RslEntry {
    /// SWC path as written (`libs/framework.swc`, relative to the config).
    pub swc: String,
    /// RSL URLs (`<rsl-url>` children), possibly empty.
    pub urls: Vec<String>,
}

/// One `<frames><frame>` entry: the frame label plus the class names
/// exported on that frame (`FlexMovie` config-frame list,
/// `FramesConfiguration.cfgFrame`: first arg = label, rest = class names).
/// Layered in file order like the other sections.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrameEntry {
    /// Frame label (`FrameInfo.label`).
    pub label: String,
    /// Class names listed for the frame (`FrameInfo.frameClasses`).
    pub classes: Vec<String>,
}

/// The config-file sections `flex-config` does not model, in layer order
/// (later files append, mirroring sequential `FileConfigurator.load`).
/// Scalars (`use-network`, `default-*`) are last-wins; lists append.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtraConfig {
    /// Raw `<source-path><path-element>` entries (unexpanded).
    pub source_path: Vec<String>,
    /// `(uri, manifest)` from `<namespaces><namespace>`, manifest as written.
    pub namespaces: Vec<(String, String)>,
    /// Raw `<theme><filename>` entries (unexpanded).
    pub themes: Vec<String>,
    /// `<runtime-shared-library-path>` entries in file order.
    pub rsls: Vec<RslEntry>,
    /// `<static-link-runtime-shared-libraries>` (default true, like the SDK).
    pub static_link_rsl: bool,
    /// `<use-network>` (default true, like the SDK); `None` = unset.
    pub use_network: Option<bool>,
    /// `<default-background-color>` raw int text (hex `0x…`, `#…`, decimal);
    /// `None` = unset. Parsed by the movie module.
    pub default_background_color: Option<String>,
    /// `<default-size><width>/<height>` raw texts; `None` = unset.
    pub default_size: Option<(String, String)>,
    /// `<default-script-limits><max-recursion-depth>/<max-execution-time>`
    /// raw texts; `None` = unset.
    pub default_script_limits: Option<(String, String)>,
    /// `<default-frame-rate>` raw int text; `None` = unset.
    pub default_frame_rate: Option<String>,
    /// `<frames><frame>` entries in file order (see [`FrameEntry`]).
    pub frames: Vec<FrameEntry>,
    /// `<compiler><preloader>` class name (last layer wins); `None`
    /// when unset. Feeds `PreLink.getPreloaderClass` arm 2 under the
    /// CLI `-compiler.preloader` (airmobile-config sets
    /// `spark.preloaders.SplashScreen`).
    pub preloader: Option<String>,
    /// `<metadata>` block (title/description/publisher/creator/
    /// contributor/language/date), merged over layers like the
    /// `metadata.*` options it maps to.
    pub metadata: MetadataConfig,
}

pub mod config;
pub(crate) mod config_entries;
pub mod env;
pub mod locale;
pub mod paths;
pub mod pull;
pub mod swc_inputs;
pub mod swc_side;
pub mod theme_sheets;
pub mod validate;
