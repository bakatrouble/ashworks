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
/// `getCompatibilityVersionString()` returns `"4.16.0"`
/// (`common/MxmlConfiguration.java:70-75,103-106`). That triple is not
/// `CURRENT_VERSION` (4.16.1, `:49,68`), so `codegenCompatibilityCall`
/// emits the assignment for a default compile
/// (`flex2/tools/PreLink.java:1810-1825`); the null string and the
/// current-version arms are the two omissions (see
/// [`compatibility_assignment`]). No `flex-config.xml` sets
/// `<compatibility-version>`, so this is a code default, not a config
/// value.
pub const DEFAULT_COMPATIBILITY_VERSION: &str = "4.16.0";

/// `MxmlConfiguration.CURRENT_VERSION` triple (`VERSION_4_16_1`,
/// `common/MxmlConfiguration.java:49,68`): `codegenCompatibilityCall`
/// emits no assignment at this version.
pub const CURRENT_COMPATIBILITY_VERSION: &str = "4.16.1";

/// Parse a `major.minor.revision` compatibility string into its triple
/// (missing components are zero, mirroring `cfgCompatibilityVersion`,
/// `common/MxmlConfiguration.java:132-179`). `None` input and
/// unparseable components yield `None`.
fn version_triple(version: Option<&str>) -> Option<(u32, u32, u32)> {
    let version = version?;
    let mut parts = [0u32; 3];
    for (slot, part) in parts.iter_mut().zip(version.split('.')) {
        *slot = part.trim().parse().ok()?;
    }
    Some((parts[0], parts[1], parts[2]))
}

/// `PreLink.codegenCompatibilityCall` (`flex2/tools/PreLink.java:1810-1825`):
/// the `FlexVersion.compatibilityVersionString` assignment is empty
/// when the compatibility string is null (unset `0.0.0`,
/// `common/MxmlConfiguration.java:103-106`) or when the version int
/// equals `CURRENT_VERSION` (`:112-116,1815-1818`). Returns the version
/// string to assign, or `None` for the empty call. The import arm is
/// separate (`PreLink.java:2060-2063`): it follows the string alone.
#[must_use]
pub fn compatibility_assignment(version: Option<&str>) -> Option<&str> {
    let version = version?;
    if version_triple(Some(version)) == Some((4, 16, 1)) {
        return None;
    }
    Some(version)
}

/// `PreLink.getPreloaderClass` (`flex2/tools/PreLink.java:2110-2129`):
/// the root-attribute `preloader` wins verbatim; otherwise the
/// configured `-compiler.preloader` (trimmed; empty yields no class);
/// otherwise the version default — `mx.preloaders.DownloadProgressBar`
/// below `VERSION_4_0` (`common/MxmlConfiguration.java:64`), else
/// `mx.preloaders.SparkDownloadProgressBar`. An unset version reads as
/// the current version (`common/MxmlConfiguration.java:112-116`).
#[must_use]
pub fn get_preloader_class(
    root_preloader: Option<&str>,
    configured_preloader: Option<&str>,
    compatibility_version: Option<&str>,
) -> Option<String> {
    if let Some(root) = root_preloader {
        return Some(root.to_string());
    }
    if let Some(configured) = configured_preloader {
        let trimmed = configured.trim();
        return if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        };
    }
    let below_four = version_triple(compatibility_version).is_some_and(|(major, _, _)| major < 4);
    Some(
        if below_four {
            "mx.preloaders.DownloadProgressBar"
        } else {
            "mx.preloaders.SparkDownloadProgressBar"
        }
        .to_string(),
    )
}

/// `PreLink.locateStyleDefaults` entry pick
/// (`flex2/tools/PreLink.java:307-348`): when a compatibility string
/// exists, the version-suffixed `defaults-<version>.css` entry wins;
/// the plain `defaults.css` is the fallback (`:312-337`).
#[must_use]
pub fn select_defaults_css(
    entries: &[String],
    compatibility_version: Option<&str>,
) -> Option<String> {
    if let Some(version) = compatibility_version {
        let versioned = format!("defaults-{version}.css");
        if entries.iter().any(|entry| entry == &versioned) {
            return Some(versioned);
        }
    }
    entries
        .iter()
        .find(|entry| entry.as_str() == "defaults.css")
        .cloned()
}

/// Knobs for the generated units [`crate::prelink::DependencyPreLink`] injects.
///
/// Mirrors the `Configuration` / `CompilerConfiguration` slice `PreLink`
/// reads: `generateFrameLoader` (`-generate-frame-loader`, default true),
/// `keepGeneratedActionScript` + generated directory (`-keep-generated…`),
/// `locales` (`-locale`, default `en_US`), the `-frames.frame` list, and
/// `-include-resource-bundles`. `main_source` pins the main unit
/// (default: auto-detect — the application/module/component target).
#[expect(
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
    /// `None` omits the line, and [`CURRENT_COMPATIBILITY_VERSION`]
    /// omits the assignment but keeps the import
    /// (`PreLink.codegenCompatibilityCall`, `flex2/tools/PreLink.java:1810-1825,2060-2063`).
    pub compatibility_version: Option<String>,
    /// Custom `preloader="…"` root attribute class (dotted), harvested
    /// from the root unit; wins over [`Self::compiler_preloader`]
    /// (`PreLink.getPreloaderClass`, `flex2/tools/PreLink.java:2110-2114`).
    pub preloader: Option<String>,
    /// Configured `-compiler.preloader` class (dotted), trimmed by
    /// [`get_preloader_class`]; an explicitly empty value selects no
    /// preloader class (`flex2/tools/PreLink.java:2116-2122`).
    pub compiler_preloader: Option<String>,
    /// Class-valued `splashScreenImage="…"` root attribute (dotted),
    /// harvested from the root unit: the generated loader imports it
    /// (`PreLink.codegenImports`, `flex2/tools/PreLink.java:2088-2094`)
    /// and carries it in `info()` (`:2221-2222`). Embed-valued splash
    /// attributes take the embed-var arm instead (the two fields
    /// below; `DocumentBuilder.generateLoaderInfo`,
    /// `DocumentBuilder.java:1304-1324`).
    pub splash_screen_image: Option<String>,
    /// `@Embed(…)`-valued `splashScreenImage` carrier prop name on
    /// the generated loader class (`rootAttributeEmbedNames`;
    /// `DocumentBuilder.java:1321-1322`, `PreLink.java:2219-2220`):
    /// `info()` carries it unquoted and no class import is emitted.
    pub splash_screen_image_embed_name: Option<String>,
    /// `AtEmbed.codegenEmbedVar()` text for the splash embed carrier
    /// (`rootAttributeEmbedVars`; `DocumentBuilder.java:1318-1321`,
    /// emitted by `PreLink.codegenEmbeddedApplicaitonAttributes`,
    /// `PreLink.java:2153-2160`).
    pub splash_screen_image_embed_var: Option<String>,
    /// `-externs` class names (dotted) whose units' resource bundles
    /// become the FlexInit external set
    /// (`PreLink.processResourceBundleNames`,
    /// `flex2/tools/PreLink.java:848-865`).
    pub externs: Vec<String>,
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
            compiler_preloader: None,
            splash_screen_image: None,
            splash_screen_image_embed_name: None,
            splash_screen_image_embed_var: None,
            externs: Vec::new(),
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
