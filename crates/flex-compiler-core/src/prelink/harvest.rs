//! SWC-closure harvests for generated batches: loader mixins,
//! resource-bundle names, and `[AccessibilityClass]` /
//! `[ResourceBundle]` metadata over the reachable closure.

use super::batch::GeneratedBatch;
use super::rsl_harvest::{loader_rsl_groups, qualified_type_selectors};
use crate::CompilationUnit;
use crate::GeneratedKind;
use crate::codegen::{self, LoaderData, LoaderKind, PreLinkConfig, WatcherData};
use std::collections::HashMap;

/// `info()` mixin list for loader units: the generated FlexInit (MXML
/// roots only) + Styles classes plus the framework `StyleManagerImpl`
/// mixin the reference always links. Additional `[Mixin]` classes from
/// the round-1 pull closure append after the trio via
/// [`extend_mixins`] (Java `processInitClass` unions `u.mixins` over
/// the batch inventory; the loader source is injected once, so the
/// first batch's hits are the effective snapshot).
pub(super) fn loader_mixins(flex_init: Option<&str>, styles: &str) -> Vec<String> {
    let mut mixins = Vec::new();
    if let Some(flex_init) = flex_init {
        mixins.push(flex_init.to_string());
    }
    mixins.push(styles.to_string());
    mixins.push("mx.styles.StyleManagerImpl".to_string());
    mixins
}

/// Append harvested `[Mixin]` classes not already in the trio.
pub(super) fn extend_mixins(mut mixins: Vec<String>, extra: &[String]) -> Vec<String> {
    for name in extra {
        if !mixins.contains(name) {
            mixins.push(name.clone());
        }
    }
    mixins
}

/// Sorted, deduped resource bundle names over all units (mirrors the
/// `TreeSet` in `PreLink.processResourceBundleNames`) plus configured
/// extras and SWC-harvested `[ResourceBundle]` names.
pub(super) fn collected_bundles(units: &[CompilationUnit], config: &PreLinkConfig) -> Vec<String> {
    // Generated locale bundle units (`en_US$alert_properties` …) carry
    // their own bundle name in their history; the reference list only
    // counts bundles whose classes the closure references, so generated
    // bundle units never contribute.
    let is_bundle_unit = |unit: &CompilationUnit| {
        !unit.definitions.is_empty() && unit.definitions.iter().all(|def| def.contains('$'))
    };
    let mut names: Vec<String> = units
        .iter()
        .filter(|unit| !is_bundle_unit(unit))
        .flat_map(|unit| unit.resource_bundle_history.iter().cloned())
        .chain(config.extra_resource_bundles.iter().cloned())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// `(accessibility implementations, bundle names, mixin classes,
/// remote-class aliases)` harvested over the reachable SWC closure
/// (mirrors `processInitClass`; empty without an SWC libpath).
pub(super) type HarvestedMetadata = (Vec<String>, Vec<String>, Vec<String>, Vec<(String, String)>);

pub(super) fn harvested_metadata(
    swc: &crate::resolve::SwcLibpath,
    units: &[CompilationUnit],
    extra_roots: &[String],
    initial_sources: &[String],
    jobs: usize,
) -> HarvestedMetadata {
    let mut accessibility: std::collections::HashMap<String, String> = HashMap::default();
    let mut bundles: std::collections::HashMap<String, String> = HashMap::default();
    let mut remote_classes: std::collections::HashMap<String, String> = HashMap::default();
    let mut mixin_classes: std::collections::HashSet<String> = std::collections::HashSet::new();
    // Slice 30: one library.swf walk per SWC yields all four maps;
    // at `jobs > 1` per-file reads fan out on the cached pool indexed
    // by location order (fold stays serial: first-wins, mixin extend).
    // Sequential fallback runs on one spawned worker (FLEX-253).
    let locations = swc.locations();
    let per_file: Vec<Option<flex_swc::SwcClassMetadata>> = if jobs > 1
        && locations.len() > 1
        && let Some(pool) = crate::adapters::pool::cached_pool(jobs.min(locations.len()))
    {
        pool.install(|| {
            use rayon::prelude::*;
            locations
                .par_iter()
                .map(|location| {
                    flex_swc::class_metadata_all_from_swc(std::path::Path::new(location)).ok()
                })
                .collect()
        })
    } else {
        crate::adapters::pool::run_on_worker(|| {
            locations
                .iter()
                .map(|location| {
                    flex_swc::class_metadata_all_from_swc(std::path::Path::new(location)).ok()
                })
                .collect()
        })
    };
    for meta in per_file.into_iter().flatten() {
        mixin_classes.extend(meta.mixins);
        for (class, value) in meta.accessibility {
            accessibility.entry(class).or_insert(value);
        }
        for (class, value) in meta.resource_bundles {
            bundles.entry(class).or_insert(value);
        }
        for (class, value) in meta.remote_classes {
            remote_classes.entry(class).or_insert(value);
        }
    }
    if accessibility.is_empty()
        && bundles.is_empty()
        && mixin_classes.is_empty()
        && remote_classes.is_empty()
    {
        return (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    }
    let roots: Vec<String> = super::reach::root_deps(units)
        .into_iter()
        .chain(
            units
                .iter()
                .flat_map(|unit| unit.definitions.iter().cloned()),
        )
        .chain(extra_roots.iter().cloned())
        .filter(|name| !name.contains('$'))
        .collect();
    let reachable = super::reach::reachable_with_skins(swc, roots);
    let mut defs: Vec<String> = reachable.iter().cloned().collect();
    defs.sort();
    let mut bundle_names: Vec<String> = Vec::new();
    let mut mixin_hits: Vec<String> = Vec::new();
    let mut aliases: Vec<(String, String)> = Vec::new();
    for def in &defs {
        if let Some(value) = bundles.get(def)
            && !bundle_names.contains(value)
        {
            bundle_names.push(value.clone());
        }
        if mixin_classes.contains(def) {
            mixin_hits.push(def.clone());
        }
        if let Some(alias) = remote_classes.get(def) {
            aliases.push((def.clone(), alias.clone()));
        }
    }
    // Accessibility impls feed the outer `HashSet` per unit in
    // inventory (`sources` append) order (`PreLink.java:989-1028`),
    // not sorted-def order: within a bucket the first-inserted impl
    // wins the walk (`PreLink.java:1629-1645`). Per-unit impl lists
    // (def order, deduped) come from the same `unit_groups` inventory
    // the inheriting-style harvest uses.
    let groups = super::wave_graph::unit_groups(swc, units, initial_sources, &reachable);
    let acc_units: Vec<Vec<String>> = groups
        .iter()
        .map(|group| {
            let mut impls: Vec<String> = Vec::new();
            for def in group {
                if let Some(value) = accessibility.get(def)
                    && !impls.contains(value)
                {
                    impls.push(value.clone());
                }
            }
            impls
        })
        .collect();
    let ordered = super::flexinit_harvest::accessibility_order(&acc_units);
    (ordered, bundle_names, mixin_hits, aliases)
}

/// `_<Main>WatcherSetupUtil` unit (bindings present in the document).
pub(super) fn push_watcher_unit(
    package: &str,
    class: &str,
    chains: Option<&Vec<(usize, Vec<String>)>>,
    batch: &mut GeneratedBatch,
) {
    let watcher = codegen::watcher_setup_class(package, class);
    let main = if package.is_empty() {
        class.to_string()
    } else {
        format!("{package}.{class}")
    };
    batch.push((
        codegen::watcher_setup_source(&watcher),
        codegen::emit_watcher_setup_util(&WatcherData {
            class_name: watcher,
            main_class: main,
            chains: chains.cloned(),
        }),
        false,
        GeneratedKind::WatcherSetup,
    ));
}

/// `mxml.watcher_chains` context value (`0#a@p|1#b.q@change`) back to
/// `(binding id, segments)` pairs.
pub(super) fn parse_watcher_chains(text: &str) -> Option<Vec<(usize, Vec<String>)>> {
    if text.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for part in text.split('|') {
        let (bid, segs) = part.split_once('#')?;
        let bid: usize = bid.parse().ok()?;
        if segs.is_empty() {
            return None;
        }
        out.push((bid, segs.split('.').map(str::to_string).collect()));
    }
    Some(out)
}

pub(super) fn split_dotted(dotted: &str) -> (String, String) {
    match dotted.rsplit_once('.') {
        Some((package, class)) => (package.to_string(), class.to_string()),
        None => (String::new(), dotted.to_string()),
    }
}

/// Reference QNames of a generated `_Styles` body, as extra harvest roots. Java's inventory at `processResourceBundleNames` time already includes the compiled `_Styles` unit (`StylesContainer` generates it during analyze, before `PreLink` runs), so its references pull the SWC units whose `[ResourceBundle]` histories land in the loader list (HaloFocusRect → … → UIComponent → skins/core + EffectManager). The port generates the styles body in the same batch as the loader, so its references seed the harvest directly. Unparseable bodies (the hermetic stub always parses) yield no roots.
pub(super) fn styles_dep_roots(code: &str) -> Vec<String> {
    let mut roots: Vec<String> = Vec::new();
    if let Ok(program) = asc_frontend::parser::parse(code) {
        roots = crate::adapters::asc_dependency_qnames(&program, "_Styles", None, true)
            .into_iter()
            .map(|dep| dep.qname)
            .collect();
    }
    // The resolver harvest drops call-base/member uses
    // (`mx.skins.halo.HaloFocusRect` as a value, `ObjectUtil.compare(…)`)
    // that the compiled unit's harvest captures; the generated body's
    // import list names exactly those classes (the generator emits no
    // unused imports), so seed them too.
    for line in code.lines() {
        let Some(rest) = line.trim().strip_prefix("import ") else {
            continue;
        };
        let qname = rest
            .trim_end_matches(';')
            .split_whitespace()
            .next()
            .unwrap_or("");
        if !qname.is_empty() && !roots.iter().any(|root| root == qname) {
            roots.push(qname.to_string());
        }
    }
    roots
}

/// Java `loaderClassBase` gate (AS roots): the window class when the
/// root unit carries an inheritance (`i`-kind) dependency on
/// `mx.modules.ModuleBase` — the direct superclass whose
/// `[Frame(factoryClass="mx.core.FlexModuleFactory")]` metadata
/// `As3Compiler.getParentLoader` reads. Window = the unit's last
/// top-level definition (Java `topLevelDefinitions.last()`).
pub(super) fn as_window(unit: Option<&CompilationUnit>) -> Option<String> {
    let unit = unit?;
    let has_base = unit.dependencies.iter().enumerate().any(|(index, dep)| {
        let kind = unit.dependency_kinds.get(index).map_or("", String::as_str);
        kind.contains('i') && dep.replace(':', ".") == "mx.modules.ModuleBase"
    });
    if has_base {
        unit.definitions.last().cloned()
    } else {
        None
    }
}

/// FlexModuleFactory subclass for an AS root whose base knows a loader
/// (`PreLink.processLoaderClass` AS branch): no Styles/FlexInit mixins
/// (the reference factory `info()` carries none), bundles/locales/fonts
/// harvest like the CSS factory. When no loader is generated, the
/// `_CompiledResourceBundleInfo` class takes its place
/// (`processCompiledResourceBundleInfoClass`, gated on non-empty
/// locales and bundle names).
pub(super) fn as_factory(
    config: &PreLinkConfig,
    bundle_names: &[String],
    window: Option<&str>,
    batch: &mut GeneratedBatch,
) {
    let window = match window {
        Some(window) if config.generate_frame_loader => window,
        _ => {
            if !config.locales.is_empty() && !bundle_names.is_empty() {
                batch.push((
                    codegen::BUNDLE_INFO_SOURCE.to_string(),
                    codegen::emit_resource_bundle_info(&config.locales, bundle_names),
                    true,
                    GeneratedKind::BundleInfo,
                ));
            }
            return;
        }
    };
    let factory = codegen::factory_class(window, "mx.core.FlexModuleFactory");
    batch.push((
        codegen::loader_source(&factory),
        codegen::emit_loader(&LoaderData {
            class_name: factory,
            kind: LoaderKind::ModuleFactory,
            main_class: window.to_string(),
            mixins: Vec::new(),
            locales: config.locales.clone(),
            resource_bundles: bundle_names.to_vec(),
            fonts: config.fonts.clone(),
            frames: config.frames.clone(),
            preloader: None,
            // Null root attributes: `getPreloaderClass`
            // (PreLink.java:2110-2129) resolves the configured
            // preloader or the compatibility-version default.
            preloader_import: codegen::get_preloader_class(
                None,
                config.compiler_preloader.as_deref(),
                config.compatibility_version.as_deref(),
            ),
            runtime_dpi_provider_import: None,
            splash_screen_image: None,
            splash_screen_image_embed_name: None,
            splash_screen_image_embed_var: None,
            qualified_type_selectors: qualified_type_selectors(config),
            is_library: config.is_library,
            compatibility_version: config.compatibility_version.clone(),
            cd_rsls: loader_rsl_groups(config).0,
            placeholder_rsls: loader_rsl_groups(config).1,
            rsls: config.runtime_urls.clone(),
            defaults: config.loader_defaults.clone(),
        }),
        true,
        GeneratedKind::ModuleFactoryLoader,
    ));
}

/// Styles + FlexModuleFactory subclass for a stylesheet root.
pub(super) fn css_batch(
    config: &PreLinkConfig,
    bundle_names: &[String],
    stem: &str,
    styles_text: Option<codegen::StylesBody>,
    batch: &mut GeneratedBatch,
) {
    let styles = codegen::styles_class(stem);
    super::styles_unit::push_styles_unit(config, styles_text, stem, false, batch);
    if config.generate_frame_loader {
        let factory = codegen::factory_class(stem, "mx.core.FlexModuleFactory");
        batch.push((
            codegen::loader_source(&factory),
            codegen::emit_loader(&LoaderData {
                class_name: factory,
                kind: LoaderKind::ModuleFactory,
                main_class: stem.to_string(),
                mixins: loader_mixins(None, &styles),
                locales: config.locales.clone(),
                resource_bundles: bundle_names.to_vec(),
                fonts: config.fonts.clone(),
                frames: config.frames.clone(),
                preloader: None,
                // Null root attributes: `getPreloaderClass`
                // (PreLink.java:2110-2129) resolves as above.
                preloader_import: codegen::get_preloader_class(
                    None,
                    config.compiler_preloader.as_deref(),
                    config.compatibility_version.as_deref(),
                ),
                runtime_dpi_provider_import: None,
                splash_screen_image: None,
                splash_screen_image_embed_name: None,
                splash_screen_image_embed_var: None,
                qualified_type_selectors: qualified_type_selectors(config),
                is_library: config.is_library,
                compatibility_version: config.compatibility_version.clone(),
                cd_rsls: loader_rsl_groups(config).0,
                placeholder_rsls: loader_rsl_groups(config).1,
                rsls: config.runtime_urls.clone(),
                defaults: config.loader_defaults.clone(),
            }),
            true,
            GeneratedKind::ModuleFactoryLoader,
        ));
    }
}

/// SWC-harvest roots: compiled-`_Styles` references plus `-includes`
/// classes (Java `getIncludeClasses` mounts them as inventory roots).
pub(super) fn harvest_roots(
    body: Option<&codegen::StylesBody>,
    includes: &[String],
) -> Vec<String> {
    let mut roots = body.map_or_else(Vec::new, |b| styles_dep_roots(&b.code));
    roots.extend(includes.iter().cloned());
    roots
}
