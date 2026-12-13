//! Generated compilation units: the `flex2.tools.PreLink` / `FlexInit` /
//! `SystemManager` / bootstrap-generator port.
//!
//! Java counterparts (all hand-rolled here — no template engine):
//!
//! * `flex2.tools.PreLink.processInitClass` + `codegenFlexInit` — the
//!   `_<Main>_FlexInit` mixin class (`[Mixin]`, static `init` wiring the
//!   child manager, style manager, effect triggers, accessibility,
//!   remote-class aliases, inheriting styles).
//! * `PreLink.processLoaderClass` + `codegenModuleFactory` — the
//!   `_<Main>_mx_managers_SystemManager` subclass for Application roots
//!   (and the `_<Main>_mx_core_FlexModuleFactory` /
//!   `<Stem>_mx_core_FlexModuleFactory` variant for Module / CSS roots,
//!   whose base is `mx.core.FlexModuleFactory`).
//! * `flex2.compiler.css.StylesContainer.processDependencies` — the
//!   `_<Main>_Styles` source (style init hook; the filtered-declaration
//!   body is a documented gap, see below).
//! * `flex2.compiler.as3.binding.DataBindingExtension` watcher-setup side —
//!   the `_<Main>WatcherSetupUtil` class (static `init` + `setup`
//!   skeleton; per-binding dispatch is future work).
//! * `flex2.compiler.i18n.I18nUtils.codegenCompiledResourceBundleInfo` —
//!   `_CompiledResourceBundleInfo` (exact shape).
//! * `I18nUtils.getGeneratedResourceModule` / `codegenResourceModule` —
//!   the `GeneratedResourceModule` class for `-include-resource-bundles`
//!   (no corpus case exercises it; covered by unit tests).
//!
//! Naming rules mirror the Java exactly (`DocumentBuilder`
//! `generateLoaderInfo`, `MxmlDocument.getWatcherSetupUtilClassName`,
//! `StylesContainer.processDependencies`, `PreLink.saveGenerated`):
//!
//! * FlexInit: `_<Class>_FlexInit`, source `_<Class>_FlexInit-generated.as`.
//! * Loader: `_<Class>_<sanitized base>` (e.g.
//!   `_HelloWorld_mx_managers_SystemManager`), source without the
//!   `-generated` suffix; the CSS-root form has no leading underscore
//!   (`BasicTests_mx_core_FlexModuleFactory`). On disk (`-keep-generated`)
//!   loader/factory sources gain the `-generated` suffix
//!   (`saveGenerated`); the rest keep their link names.
//! * Styles: `_<Class>_Styles` / `_<Stem>_Styles`, source identical.
//! * WatcherSetupUtil: `_<Package>_<Class>WatcherSetupUtil` (package dots
//!   become underscores; default package: `_<Class>WatcherSetupUtil`).
//! * Bundle info: `_CompiledResourceBundleInfo`,
//!   source `…-generated.as`.
//!
//! Every emitted source parses with `asc-frontend`, passes
//! `AscAdapter::analyze` with zero errors (all framework references are
//! imports the resolver tolerates open-world), and emits real ABC via
//! [`crate::abc_emit`] — the same asc→abc path the adapters use.
//!
//! One deliberate deviation from the reference text: the loader classes
//! do not `implement ISWFContext` (and do not import it). `flashx.*` is
//! not an external prefix in the analyzer, so that import can never
//! resolve through the driver symbol table (not even with full SWC
//! seeding — imports consult parsed packages, not the catalog); keeping
//! it would fail our own `analyze`. The `callInContext` member the
//! interface requires is still emitted.
//!
//! Deliberate gaps (each documented at its site):
//!
//! * Style declaration bodies (`StyleDef.vm` / `StyleModule.vm` ports):
//!   `_Styles.init` grabs the style manager but carries no
//!   per-selector `setLocalStyle` statements yet.
//! * Embed asset classes (`_class_embed_css_…_…`): their names embed Java
//!   `String.hashCode` / `HashMap.hashCode` values, which are not
//!   reproducible here; the `flex-media` transcoder port owns them.
//! * `auxGenerateInfo` root attributes (`creationComplete`, preloader
//!   overrides, `backgroundColor`, …): `flex-mxml`'s builder owns them.
//! * Effect triggers / remote aliases / accessibility / inheriting-style
//!   discovery across units: inputs exist on [`PreLinkConfig`] so the CLI
//!   (or a future analyzer) can supply them; the driver does not collect
//!   them yet.
//! * `is_application` detection reads the MXML root tag local name
//!   (`Application` / `Module`); Java reads superclass `[Frame
//!   (factoryClass)]` metadata through the type table.
//! * The AS-root `loaderClassBase` path is implemented for the direct
//!   `mx.modules.ModuleBase` base only (an `i`-kind dependency on the
//!   root unit); other loader-aware bases are not generalized.

use std::path::{Path, PathBuf};

mod bundles;
mod flex_init;
mod loader;
mod scrape;
mod styles;
mod styles_body;
mod watcher;

pub use bundles::{
    ResourceModuleData, emit_resource_bundle_info, emit_resource_module, keep_generated_sources,
};
pub use flex_init::{
    DEFAULT_ACCESSIBILITY, DEFAULT_EFFECT_TRIGGERS, DEFAULT_INHERITING_STYLES,
    DEFAULT_REMOTE_ALIASES, FlexInitData, ServicesConfig, emit_flex_init, services_block,
};
pub use loader::{LoaderData, LoaderKind, emit_library_root_factory, emit_loader};
pub use scrape::{css_stem, mxml_root_local, scrape_mixins, scrape_resource_bundles};
pub use styles::{EmbedAsset, StylesData, emit_styles};
pub use styles_body::{EmbedClass, StyleBodyInput, StylesBody, styles_body};
pub use watcher::{WatcherData, emit_watcher_setup_util};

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
    /// absent the reference uses [`DEFAULT_COMPATIBILITY_VERSION`] (`"4.16.0"`,
    /// the corpus build); `None` omits the line.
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
    pub frame_rate: Option<String>,
    pub height: Option<String>,
    pub max_height: Option<String>,
    pub max_width: Option<String>,
    pub min_height: Option<String>,
    pub min_width: Option<String>,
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
        }
    }
}

/// Java `String.replaceAll("[^A-Za-z0-9]", "_")`, as used for generated
/// loader class names.
#[must_use]
pub fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// Whether an MXML root tag local name marks a loader-aware root
/// (`Application` / `Module`). Approximation of the Java rule (superclass
/// `[Frame(factoryClass)]` metadata via the type table).
#[must_use]
pub fn is_loader_root(local: &str) -> bool {
    local == "Application" || local == "Module"
}

/// `_<Class>_FlexInit` (no package prefix — mirrors `DocumentBuilder`).
#[must_use]
pub fn flex_init_class(main_class: &str) -> String {
    sanitize(&format!("_{main_class}_FlexInit"))
}

/// `_<Class>_FlexInit-generated.as`.
#[must_use]
pub fn flex_init_source(main_class: &str) -> String {
    format!("{}-generated.as", flex_init_class(main_class))
}

/// `_<Class>_<sanitized base>` for MXML roots (`_` + class + `_` + base,
/// then sanitized — mirrors `DocumentBuilder.generateLoaderInfo`).
#[must_use]
pub fn loader_class(main_class: &str, base: &str) -> String {
    sanitize(&format!("_{main_class}_{}", base.replace(':', ".")))
}

/// `<Window>_<sanitized base>` for non-MXML roots (no leading underscore —
/// mirrors `PreLink.processLoaderClass`'s AS branch, which the CSS root
/// takes through `loaderClassBase`).
#[must_use]
pub fn factory_class(window_class: &str, base: &str) -> String {
    sanitize(&format!("{window_class}_{}", base.replace(':', ".")))
}

/// Loader source name (link-report form, no `-generated` suffix).
#[must_use]
pub fn loader_source(class: &str) -> String {
    format!("{class}.as")
}

/// `_<Class>_Styles` (mirrors `StylesContainer.processDependencies`).
#[must_use]
pub fn styles_class(main_class: &str) -> String {
    sanitize(&format!("_{main_class}_Styles"))
}

/// `_<Package_>Class WatcherSetupUtil` (mirrors
/// `MxmlDocument.getWatcherSetupUtilClassName`).
#[must_use]
pub fn watcher_setup_class(package: &str, class: &str) -> String {
    if package.is_empty() {
        sanitize(&format!("_{class}WatcherSetupUtil"))
    } else {
        sanitize(&format!(
            "_{}_{class}WatcherSetupUtil",
            package.replace('.', "_")
        ))
    }
}

/// WatcherSetupUtil source name (link-report form).
#[must_use]
pub fn watcher_setup_source(class: &str) -> String {
    format!("{class}.as")
}

/// `_CompiledResourceBundleInfo` (mirrors `I18nUtils`).
pub const BUNDLE_INFO_CLASS: &str = "_CompiledResourceBundleInfo";
/// `_CompiledResourceBundleInfo-generated.as`.
pub const BUNDLE_INFO_SOURCE: &str = "_CompiledResourceBundleInfo-generated.as";

/// On-disk name under `-keep-generated` (mirrors `PreLink.saveGenerated`):
/// `X.as` → `X-generated.as`; names already carrying `-generated.as` (and
/// the style/watcher sources, which never pass through `saveGenerated`)
/// are unchanged. `renamed` selects the loader/factory/FlexInit/bundle
/// path (`true`) vs the style/watcher path (`false`).
#[must_use]
pub fn keep_name(link_name: &str, renamed: bool) -> String {
    const SUFFIX: &str = "-generated.as";
    if !renamed {
        return link_name.to_string();
    }
    let is_as = Path::new(link_name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("as"));
    if link_name.ends_with(SUFFIX) || !is_as {
        return link_name.to_string();
    }
    let stem = &link_name[..link_name.len() - ".as".len()];
    format!("{stem}{SUFFIX}")
}

/// `MxmlCompiler.getGeneratedName` path form: package components become
/// subdirectories under the generated directory (`a.b.C` →
/// `a/b/C<suffix>`), flat when the package is empty.
#[must_use]
pub fn generated_name(package: &str, class: &str, suffix: &str) -> String {
    if package.is_empty() {
        format!("{class}{suffix}")
    } else {
        format!("{}/{class}{suffix}", package.replace('.', "/"))
    }
}

/// Write one generated source when `-keep-generated` is on. Returns the
/// path written, or `None` when keeping is disabled.
#[must_use]
pub fn maybe_keep_generated(
    config: &PreLinkConfig,
    link_name: &str,
    renamed: bool,
    code: &str,
) -> Option<PathBuf> {
    if !config.keep_generated {
        return None;
    }
    let dir = config
        .generated_dir
        .clone()
        .unwrap_or_else(|| PathBuf::from("."));
    let disk = keep_name(link_name, renamed);
    let path = dir.join(&disk);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok()?;
    }
    std::fs::write(&path, code).ok()?;
    Some(path)
}

/// Quote each item for AS3 array literals (`[ "a", "b" ]`).
fn quoted_list(items: &[String]) -> String {
    items
        .iter()
        .map(|item| format!("\"{item}\""))
        .collect::<Vec<_>>()
        .join(", ")
}
