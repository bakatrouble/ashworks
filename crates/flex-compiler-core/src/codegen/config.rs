//! PreLink configuration types and RSL application-domain resolution.

use std::path::PathBuf;

use super::ServicesConfig;

/// One `-frames.frame` entry: `label classname[,classname…]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameInfo {
    pub label: String,
    pub classes: Vec<String>,
}

impl FrameInfo {
    pub fn new(label: impl Into<String>, classes: Vec<String>) -> Self {
        FrameInfo {
            label: label.into(),
            classes,
        }
    }
}

/// Default `compiler.mxml.compatibility-version` string written into the
/// generated FlexInit when the flag is absent.
///
/// Java `MxmlConfiguration` seeds `major = LATEST_MAJOR_VERSION` (4),
/// `minor = LATEST_MINOR_VERSION` (16), `revision = 0`, so its
/// `getCompatibilityVersionString()` returns `"4.16.0"` and
/// `PreLink.codegenCompatibilityCall` emits the `FlexVersion` assignment
/// (`MxmlConfiguration.java:70-75,103-106,112-116`; `PreLink.java:1810-1825`).
/// No `flex-config.xml` sets `<compatibility-version>`, so this is a code
/// default, not a config value.
pub const DEFAULT_COMPATIBILITY_VERSION: &str = "4.16.0";

/// Knobs for the generated units [`crate::DependencyPreLink`] injects.
///
/// Mirrors the `Configuration` / `CompilerConfiguration` slice `PreLink`
/// reads: `generateFrameLoader` (`-generate-frame-loader`, default true),
/// `keepGeneratedActionScript` + generated directory (`-keep-generated…`),
/// `locales` (`-locale`, default `en_US`), the `-frames.frame` list, and
/// `-include-resource-bundles`. `main_source` pins the main unit
/// (default: auto-detect — the application/module/component target).
#[allow(
    clippy::struct_excessive_bools,
    reason = "prelink config fields mirror independent CLI flags"
)]
#[derive(Debug, Clone)]
pub struct PreLinkConfig {
    /// `-generate-frame-loader` (default true): emit the SystemManager /
    /// FlexModuleFactory loader subclass for loader-aware roots.
    pub generate_frame_loader: bool,
    /// `-compiler.keep-generated-actionscript`: write generated sources to
    /// [`PreLinkConfig::generated_dir`].
    pub keep_generated: bool,
    /// Directory for kept sources (Java: `CompilerConfiguration`
    /// generated directory).
    pub generated_dir: Option<PathBuf>,
    /// `-locale` values used by the bundle-info unit (default `en_US`).
    pub locales: Vec<String>,
    /// Explicit main-unit source name (defaults to auto-detection).
    pub main_source: Option<String>,
    /// `-frames.frame` entries, surfaced in the loader `info()` map.
    pub frames: Vec<FrameInfo>,
    /// `-include-resource-bundles`: emits a `GeneratedResourceModule` unit.
    pub include_resource_bundles: Vec<String>,
    /// `-includes` classes: forced link roots whose reachable closure
    /// feeds the SWC metadata harvests (Java `getIncludeClasses` pulls
    /// them into the unit inventory the harvests union over).
    pub include_classes: Vec<String>,
    /// Extra bundle names folded into `_CompiledResourceBundleInfo`
    /// (beyond those scraped from unit sources).
    pub extra_resource_bundles: Vec<String>,
    /// `[EffectManager]` triggers: `(name, event)` pairs.
    pub effect_triggers: Vec<(String, String)>,
    /// `[RemoteClass]` aliases: `(class, alias)` pairs.
    pub remote_aliases: Vec<(String, String)>,
    /// Transformed `-compiler.services` document for the FlexInit
    /// services block; `None` when no services file was readable.
    pub services: Option<ServicesConfig>,
    /// Accessibility implementation classes (`accessible=true`).
    pub accessibility: Vec<String>,
    /// `@font-face` declarations collected from units (loader `info()`
    /// fonts entry + embedded-font registration in `create()`).
    pub fonts: Vec<flex_mxml::r#gen::FontFaceInfo>,
    /// Inheriting style names registered on the style manager.
    pub inheriting_styles: Vec<String>,
    /// `FlexVersion.compatibilityVersionString` line value. When the flag is
    /// absent the reference uses [`DEFAULT_COMPATIBILITY_VERSION`] (`"4.16.0"`);
    /// `None` omits the line.
    pub compatibility_version: Option<String>,
    /// Custom `preloader="…"` root attribute class (dotted), harvested
    /// from the root unit; `None` keeps the default progress bar.
    pub preloader: Option<String>,
    /// `runtimeDPIProvider="…"` root attribute class (dotted), harvested
    /// from the root unit; its generated-loader import records the dep
    /// edge to the provider class.
    pub runtime_dpi_provider: Option<String>,
    /// Runtime-shared-library entries for the loader `cdRsls` /
    /// `placeholderRsls` info lists (one row per URL, load order).
    pub rsls: Vec<PreLinkRsl>,
    /// `-rsl-domain=swc,domain` pairs (Java alias of
    /// `runtime-shared-library-settings.application-domain`): per-SWC
    /// overrides of the application domain an RSL loads into. The
    /// reference resolves these into a `swcPath → domain` map and reads
    /// it back with `getApplicationDomain(swcPath)` when emitting each
    /// `RSLData` (`RuntimeSharedLibrarySettingsConfiguration.java:189-206`).
    pub rsl_application_domains: Vec<(String, String)>,
    /// Bare `-runtime-shared-libraries` URLs (loader `rsls` info entry;
    /// plain `{url, size}` objects, no SWC pairing).
    pub runtime_urls: Vec<String>,
    /// Root-element application-default attributes surfaced as
    /// loader `info()` string entries (harvested from the root unit).
    pub loader_defaults: LoaderDefaults,
    /// Library (SWC) compilation: the generated factory imports
    /// `flash.events.Event` when fonts are present
    /// (`PreLink.codegenEventImport`).
    pub is_library: bool,
    /// `-compiler.debug`: Java emits remote-alias leak traces in
    /// FlexInit only for debuggable compiles.
    pub debug: bool,
    /// Theme stylesheet texts `(origin, css)` from the configured
    /// `<theme>` files (`CompilerConfiguration.getThemeFiles` →
    /// `CompilerSwcContext.getThemeStyleSheets` →
    /// `StylesContainer.loadDefaultStyles` theme pass). `.css` theme
    /// files contribute themselves; theme SWCs contribute every `.css`
    /// entry (origin `<swc>$<entry>`).
    pub theme_sheets: Vec<(String, String)>,
}

/// Root `Application`/`Module` attributes the reference loader
/// `info()` carries as string entries (TreeMap-alphabetical slots).
/// `background_color` is pre-formatted (`0xAA8BA3`); `width` is only
/// set for numeric widths (percentages ride `widthPercent` metadata
/// on the document class instead).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoaderDefaults {
    pub application_dpi: Option<String>,
    pub background_color: Option<String>,
    pub current_state: Option<String>,
    pub frame_rate: Option<String>,
    pub height: Option<String>,
    pub layout: Option<String>,
    pub max_height: Option<String>,
    pub max_width: Option<String>,
    pub min_height: Option<String>,
    pub min_width: Option<String>,
    pub style_name: Option<String>,
    pub width: Option<String>,
}

/// One `-runtime-shared-library-path` URL for loader codegen
/// (`Configuration.RslPathInfo` per-URL rows). `required` is computed
/// at harvest time (the SWC contributed classes to the link).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreLinkRsl {
    /// SWC path as given on the command line / config file.
    pub swc: String,
    pub url: String,
    pub policy_file_url: String,
    /// Catalog SHA-256 digest (`None` = digest-less edge).
    pub digest: Option<String>,
    pub signed: bool,
    pub required: bool,
}

/// One `RSLData(...)` constructor row in loader `info()` lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoaderRsl {
    pub url: String,
    pub policy_file_url: String,
    pub digest: String,
    pub signed: bool,
    /// Last `RSLData` argument: the application domain the RSL loads
    /// into (`PreLink.codegenRslInfoObject`, PreLink.java:1503).
    /// Resolved per SWC with [`rsl_application_domain`], defaulting to
    /// `"default"` when no override is configured.
    pub application_domain: String,
}

/// Java `RuntimeSharedLibrarySettingsConfiguration.getApplicationDomain`
/// (`RuntimeSharedLibrarySettingsConfiguration.java:189-206`): the
/// configured override whose SWC path matches, else `"default"`
/// (`ApplicationDomainTarget.DEFAULT`, line 157). A `None`/absent map and
/// a null path both take the default branch (lines 191-194).
#[must_use]
pub fn rsl_application_domain<'a>(config: &'a PreLinkConfig, swc: &str) -> &'a str {
    config
        .rsl_application_domains
        .iter()
        .find(|(path, _)| path == swc)
        .map_or("default", |(_, domain)| domain.as_str())
}

impl Default for PreLinkConfig {
    fn default() -> Self {
        PreLinkConfig {
            generate_frame_loader: true,
            keep_generated: false,
            generated_dir: None,
            locales: vec!["en_US".to_string()],
            main_source: None,
            frames: Vec::new(),
            include_resource_bundles: Vec::new(),
            include_classes: Vec::new(),
            extra_resource_bundles: Vec::new(),
            effect_triggers: Vec::new(),
            remote_aliases: Vec::new(),
            services: None,
            accessibility: Vec::new(),
            fonts: Vec::new(),
            inheriting_styles: Vec::new(),
            compatibility_version: Some(DEFAULT_COMPATIBILITY_VERSION.to_string()),
            preloader: None,
            runtime_dpi_provider: None,
            rsls: Vec::new(),
            rsl_application_domains: Vec::new(),
            runtime_urls: Vec::new(),
            loader_defaults: LoaderDefaults::default(),
            is_library: false,
            debug: false,
            theme_sheets: Vec::new(),
        }
    }
}
