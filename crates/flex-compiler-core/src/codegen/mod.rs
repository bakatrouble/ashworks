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
//!   the `GeneratedResourceModule` class for `-include-resource-bundles`.
//!
//! Naming rules mirror the Java exactly (`DocumentBuilder`
//! `generateLoaderInfo`, `MxmlDocument.getWatcherSetupUtilClassName`,
//! `StylesContainer.processDependencies`, `PreLink.saveGenerated`):
//!
//! * FlexInit: `_<Class>_FlexInit`, source `_<Class>_FlexInit-generated.as`.
//! * Loader: `_<Class>_<sanitized base>`, source without the `-generated`
//!   suffix; the CSS-root form has no leading underscore. On disk
//!   (`-keep-generated`)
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

mod bundles;
mod config;
mod flex_init;
mod genco_render;
mod loader;
mod names;
mod scrape;
mod styles;
mod styles_body;
mod styles_order;
mod watcher;

pub use bundles::{
    ResourceModuleData, emit_resource_bundle_info, emit_resource_module, keep_generated_sources,
};
pub use config::{
    CURRENT_COMPATIBILITY_VERSION, DEFAULT_COMPATIBILITY_VERSION, FrameInfo, LoaderDefaults,
    LoaderRsl, PreLinkConfig, PreLinkRsl, compatibility_assignment, get_preloader_class,
    rsl_application_domain, select_defaults_css,
};
pub use flex_init::{
    DEFAULT_ACCESSIBILITY, DEFAULT_EFFECT_TRIGGERS, DEFAULT_INHERITING_STYLES,
    DEFAULT_REMOTE_ALIASES, FlexInitData, ServicesConfig, emit_flex_init, services_block,
    services_harvest_roots,
};
pub use loader::{LoaderData, LoaderKind, emit_library_root_factory, emit_loader};
pub use names::{
    BUNDLE_INFO_CLASS, BUNDLE_INFO_SOURCE, factory_class, flex_init_class, flex_init_source,
    generated_name, is_loader_root, keep_name, loader_class, loader_source, maybe_keep_generated,
    record_watcher_dependency, sanitize, scrape_frame_factory_class, styles_class,
    watcher_dependency_names, watcher_setup_class, watcher_setup_source,
};
pub use scrape::{
    css_stem, embed_class_import_roots, mxml_root_local, scrape_as3_imports, scrape_license_reqs,
    scrape_metadata_type_deps, scrape_mixins, scrape_resource_bundles,
};
pub use styles::{EmbedAsset, StylesData, emit_styles};
pub use styles_body::{EmbedClass, StyleBodyInput, StylesBody, styles_body};
pub use watcher::{WatcherData, emit_watcher_setup_util};

/// Quote each item for AS3 array literals (`[ "a", "b" ]`).
fn quoted_list(items: &[String]) -> String {
    items
        .iter()
        .map(|item| format!("\"{item}\""))
        .collect::<Vec<_>>()
        .join(", ")
}
