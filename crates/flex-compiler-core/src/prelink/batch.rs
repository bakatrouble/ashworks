//! Generated-unit batches per main-unit role (`flex2.tools.PreLink` batch).

use super::DependencyPreLink;
use crate::generated::{
    self, FlexInitData, LoaderData, LoaderKind, PreLinkConfig, ResourceModuleData, StylesData,
    WatcherData,
};
use crate::{CompilationUnit, Source};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MainRole {
    /// `<Application>` root: FlexInit + Styles + SystemManager subclass.
    MxmlApp { package: String, class: String },
    /// `<Module>` root: FlexInit + Styles + FlexModuleFactory subclass.
    MxmlModule { package: String, class: String },
    /// Any other MXML root: bundle info (+ watcher setup with bindings).
    MxmlComponent {
        package: String,
        class: String,
        bindings: bool,
    },
    /// Stylesheet root: Styles + FlexModuleFactory subclass.
    Css { stem: String },
    /// ActionScript root: nothing (the `loaderClassBase` path is a gap).
    As,
}

/// `info()` mixin list for loader units: the generated FlexInit (MXML
/// roots only) + Styles classes plus the framework `StyleManagerImpl`
/// mixin the reference always links. SWC `[Mixin]` discovery (e.g.
/// `ActiveWindowManager`) needs class metadata the catalog lacks —
/// documented gap.
fn loader_mixins(flex_init: Option<&str>, styles: &str) -> Vec<String> {
    let mut mixins = Vec::new();
    if let Some(flex_init) = flex_init {
        mixins.push(flex_init.to_string());
    }
    mixins.push(styles.to_string());
    mixins.push("mx.styles.StyleManagerImpl".to_string());
    mixins
}

/// Sorted, deduped resource bundle names over all units (mirrors the
/// `TreeSet` in `PreLink.processResourceBundleNames`) plus configured
/// extras. Names scraped from `[ResourceBundle("…")]` metadata cover
/// source-level bundles; SWC-class bundles are invisible at driver
/// level (linker/flex-swc territory) — hence the extras hook.
fn collected_bundles(units: &[CompilationUnit], config: &PreLinkConfig) -> Vec<String> {
    let mut names: Vec<String> = units
        .iter()
        .flat_map(|unit| unit.resource_bundle_history.iter().cloned())
        .chain(config.extra_resource_bundles.iter().cloned())
        .collect();
    names.sort();
    names.dedup();
    names
}

fn split_dotted(dotted: &str) -> (String, String) {
    match dotted.rsplit_once('.') {
        Some((package, class)) => (package.to_string(), class.to_string()),
        None => (String::new(), dotted.to_string()),
    }
}

/// Locate the main unit: the `main_source` pin when set, else the first
/// preferred non-generated source (MXML loader root, then any MXML,
/// then CSS, then AS). Generated (`PreLink`-owned) sources never qualify.
pub(super) fn find_main(
    sources: &[Source],
    units: &[CompilationUnit],
    pin: Option<&str>,
    roots: &[String],
) -> Option<MainRole> {
    let unit_for = |name: &str| units.iter().find(|unit| unit.source_name == name);
    let is_generated = |source: &Source| source.owner == "PreLink";
    let mut candidates: Vec<&Source> = sources.iter().filter(|s| !is_generated(s)).collect();
    if let Some(pin) = pin {
        candidates.sort_by_key(|s| i32::from(s.name != pin));
    }
    let mut first_component: Option<MainRole> = None;
    // Pass 1: MXML roots (loader roots win immediately, in source order).
    for source in &candidates {
        if crate::resolve::mime_for_path(std::path::Path::new(&source.name))
            != Some(crate::mime::MXML)
        {
            continue;
        }
        let unit = unit_for(&source.name);
        let root_local = unit
            .and_then(|unit| unit.context.get("mxml.root_local"))
            .map(str::to_string)
            .or_else(|| {
                source
                    .load_text()
                    .ok()
                    .and_then(|text| generated::mxml_root_local(&text))
            });
        let (package, class) = unit
            .and_then(|unit| unit.context.get("mxml.class"))
            .map_or_else(
                || {
                    let (package, class) =
                        crate::adapters::derive_mxml_class_in(&source.name, roots);
                    let dotted = if package.is_empty() {
                        class.clone()
                    } else {
                        format!("{package}.{class}")
                    };
                    split_dotted(&dotted)
                },
                split_dotted,
            );
        let bindings = unit
            .and_then(|unit| unit.context.get("mxml.has_bindings"))
            .is_some_and(|flag| flag == "true");
        match root_local.as_deref() {
            Some("Application") => {
                return Some(MainRole::MxmlApp { package, class });
            }
            Some("Module") => {
                return Some(MainRole::MxmlModule { package, class });
            }
            _ => {
                if first_component.is_none() {
                    first_component = Some(MainRole::MxmlComponent {
                        package,
                        class,
                        bindings,
                    });
                }
            }
        }
    }
    if let Some(role) = first_component {
        return Some(role);
    }
    // Pass 2: AS roots (an `.as` root is always the target — staged extras
    // are MXML/CSS only — so it outranks a staged theme stylesheet).
    for source in &candidates {
        if crate::resolve::mime_for_path(std::path::Path::new(&source.name))
            == Some(crate::mime::AS)
        {
            return Some(MainRole::As);
        }
    }
    // Pass 3: CSS roots (target stylesheets stage first).
    for source in &candidates {
        if crate::resolve::mime_for_path(std::path::Path::new(&source.name))
            == Some(crate::mime::CSS)
        {
            return Some(MainRole::Css {
                stem: generated::css_stem(&source.name),
            });
        }
    }
    None
}

impl DependencyPreLink {
    /// The `(link-name, code, save-generated-rename?)` batch for a role.
    /// Pure: reads `config` + finished units only, so emitting never
    /// disturbs the driver loop.
    pub(super) fn generated_batch(
        &self,
        role: &MainRole,
        units: &[CompilationUnit],
    ) -> Vec<(String, String, bool)> {
        let config = &self.config;
        let bundle_names = collected_bundles(units, config);
        let mut batch: Vec<(String, String, bool)> = Vec::new();
        match role {
            MainRole::MxmlApp { class, .. } => mxml_batch(
                config,
                &bundle_names,
                class,
                "mx.managers.SystemManager",
                LoaderKind::SystemManager,
                self.styles_text(class, units),
                &mut batch,
            ),
            MainRole::MxmlModule { class, .. } => mxml_batch(
                config,
                &bundle_names,
                class,
                "mx.core.FlexModuleFactory",
                LoaderKind::ModuleFactory,
                self.styles_text(class, units),
                &mut batch,
            ),
            MainRole::MxmlComponent {
                package,
                class,
                bindings,
            } => component_batch(config, &bundle_names, package, class, *bindings, &mut batch),
            MainRole::Css { stem } => css_batch(
                config,
                &bundle_names,
                stem,
                self.styles_text(stem, units),
                &mut batch,
            ),
            MainRole::As => {}
        }
        if !config.include_resource_bundles.is_empty() {
            batch.push((
                "GeneratedResourceModule.as".to_string(),
                generated::emit_resource_module(&ResourceModuleData {
                    class_name: "GeneratedResourceModule".to_string(),
                    locales: config.locales.clone(),
                    bundles: config.include_resource_bundles.clone(),
                }),
                false,
            ));
        }
        batch
    }
}

/// `_<Class>_Styles` unit: the generated body (linked SWCs' `defaults.css`
/// StyleDef port, with its embed classes) when available, else the
/// hermetic stub. Shared by MXML and stylesheet roots.
fn push_styles_unit(
    config: &PreLinkConfig,
    styles_text: Option<generated::StylesBody>,
    class: &str,
    batch: &mut Vec<(String, String, bool)>,
) {
    let styles = generated::styles_class(class);
    let styles_body = styles_text.map(|body| {
        for embed in body.embed_classes {
            batch.push((format!("{}.as", embed.name), embed.code, false));
        }
        body.code
    });
    let styles_code = styles_body.unwrap_or_else(|| {
        generated::emit_styles(&StylesData {
            class_name: styles.clone(),
            embeds: Vec::new(),
            inheriting_styles: config.inheriting_styles.clone(),
        })
    });
    batch.push((format!("{styles}.as"), styles_code, false));
}

/// Styles + FlexInit + loader subclass for an MXML loader root.
/// `base`/`kind` select the Application vs Module flavor.
fn mxml_batch(
    config: &PreLinkConfig,
    bundle_names: &[String],
    class: &str,
    base: &str,
    kind: LoaderKind,
    styles_text: Option<generated::StylesBody>,
    batch: &mut Vec<(String, String, bool)>,
) {
    let styles = generated::styles_class(class);
    push_styles_unit(config, styles_text, class, batch);
    let flex_init = generated::flex_init_class(class);
    // Empty config lists fall back to the SDK's application defaults (the
    // driver does not collect per-app effect/alias/style inputs yet).
    let or_default = |given: &[(String, String)], default: &[(&str, &str)]| {
        if given.is_empty() {
            default
                .iter()
                .map(|(a, b)| ((*a).to_string(), (*b).to_string()))
                .collect()
        } else {
            given.to_vec()
        }
    };
    batch.push((
        generated::flex_init_source(class),
        generated::emit_flex_init(&FlexInitData {
            class_name: flex_init.clone(),
            effect_triggers: or_default(
                &config.effect_triggers,
                generated::DEFAULT_EFFECT_TRIGGERS,
            ),
            remote_aliases: or_default(&config.remote_aliases, generated::DEFAULT_REMOTE_ALIASES),
            accessibility: if config.accessibility.is_empty() {
                generated::DEFAULT_ACCESSIBILITY
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect()
            } else {
                config.accessibility.clone()
            },
            inheriting_styles: if config.inheriting_styles.is_empty() {
                generated::DEFAULT_INHERITING_STYLES
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect()
            } else {
                config.inheriting_styles.clone()
            },
            compatibility_version: None,
            debug: false,
        }),
        true,
    ));
    if config.generate_frame_loader {
        let loader = generated::loader_class(class, base);
        batch.push((
            generated::loader_source(&loader),
            generated::emit_loader(&LoaderData {
                class_name: loader,
                kind,
                main_class: class.to_string(),
                mixins: loader_mixins(Some(&flex_init), &styles),
                locales: config.locales.clone(),
                resource_bundles: bundle_names.to_vec(),
                frames: config.frames.clone(),
                preloader: Some("mx.preloaders.SparkDownloadProgressBar".to_string()),
                compatibility_version: config.compatibility_version.clone(),
            }),
            true,
        ));
    }
}

/// Bundle info (+ watcher setup with bindings) for a component root.
fn component_batch(
    config: &PreLinkConfig,
    bundle_names: &[String],
    package: &str,
    class: &str,
    bindings: bool,
    batch: &mut Vec<(String, String, bool)>,
) {
    if !config.locales.is_empty() {
        batch.push((
            generated::BUNDLE_INFO_SOURCE.to_string(),
            generated::emit_resource_bundle_info(&config.locales, bundle_names),
            true,
        ));
    }
    if bindings {
        let watcher = generated::watcher_setup_class(package, class);
        let main = if package.is_empty() {
            class.to_string()
        } else {
            format!("{package}.{class}")
        };
        batch.push((
            generated::watcher_setup_source(&watcher),
            generated::emit_watcher_setup_util(&WatcherData {
                class_name: watcher,
                main_class: main,
            }),
            false,
        ));
    }
}

/// Styles + FlexModuleFactory subclass for a stylesheet root.
fn css_batch(
    config: &PreLinkConfig,
    bundle_names: &[String],
    stem: &str,
    styles_text: Option<generated::StylesBody>,
    batch: &mut Vec<(String, String, bool)>,
) {
    let styles = generated::styles_class(stem);
    push_styles_unit(config, styles_text, stem, batch);
    if config.generate_frame_loader {
        let factory = generated::factory_class(stem, "mx.core.FlexModuleFactory");
        batch.push((
            generated::loader_source(&factory),
            generated::emit_loader(&LoaderData {
                class_name: factory,
                kind: LoaderKind::ModuleFactory,
                main_class: stem.to_string(),
                mixins: loader_mixins(None, &styles),
                locales: config.locales.clone(),
                resource_bundles: bundle_names.to_vec(),
                frames: config.frames.clone(),
                preloader: None,
                compatibility_version: config.compatibility_version.clone(),
            }),
            true,
        ));
    }
}
