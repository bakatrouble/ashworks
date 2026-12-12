//! Generated-unit batches per main-unit role (`flex2.tools.PreLink` batch).

use super::DependencyPreLink;
use super::harvest::{
    collected_bundles, collected_fonts, harvested_metadata, loader_mixins, parse_watcher_chains,
    push_styles_unit, push_watcher_unit, split_dotted, styles_dep_roots,
};
use crate::generated::{
    self, FlexInitData, LoaderData, LoaderKind, PreLinkConfig, ResourceModuleData,
};
use crate::{CompilationUnit, Source};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MainRole {
    /// `<Application>` root: FlexInit + Styles + SystemManager subclass
    /// (+ watcher setup with bindings).
    MxmlApp {
        package: String,
        class: String,
        bindings: bool,
        watcher_chains: Option<Vec<(usize, Vec<String>)>>,
    },
    /// `<Module>` root: FlexInit + Styles + FlexModuleFactory subclass
    /// (+ watcher setup with bindings).
    MxmlModule {
        package: String,
        class: String,
        bindings: bool,
        watcher_chains: Option<Vec<(usize, Vec<String>)>>,
    },
    /// Any other MXML root: bundle info (+ watcher setup with bindings).
    MxmlComponent {
        package: String,
        class: String,
        bindings: bool,
        watcher_chains: Option<Vec<(usize, Vec<String>)>>,
    },
    /// Stylesheet root: Styles + FlexModuleFactory subclass.
    Css { stem: String },
    /// ActionScript root: nothing (the `loaderClassBase` path is a gap).
    As,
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
        let watcher_chains = unit
            .and_then(|unit| unit.context.get("mxml.watcher_chains"))
            .and_then(parse_watcher_chains);
        match root_local.as_deref() {
            Some("Application") => {
                return Some(MainRole::MxmlApp {
                    package,
                    class,
                    bindings,
                    watcher_chains,
                });
            }
            Some("Module") => {
                return Some(MainRole::MxmlModule {
                    package,
                    class,
                    bindings,
                    watcher_chains,
                });
            }
            _ => {
                if first_component.is_none() {
                    first_component = Some(MainRole::MxmlComponent {
                        package,
                        class,
                        bindings,
                        watcher_chains,
                    });
                }
            }
        }
    }
    if let Some(role) = first_component {
        return Some(role);
    }
    // Pass 2: AS roots (an `.as` root is always the target).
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
    /// Pure: reads `config` + finished units only.
    pub(super) fn generated_batch(
        &self,
        role: &MainRole,
        units: &[CompilationUnit],
    ) -> Vec<(String, String, bool)> {
        let mut owned_config = self.config.clone();
        for font in collected_fonts(units) {
            if !owned_config.fonts.contains(&font) {
                owned_config.fonts.push(font);
            }
        }
        // Java's harvest inventory includes the compiled `_Styles`
        // unit; seed its references as harvest roots (`styles_dep_roots`).
        let styles_body = match role {
            MainRole::MxmlApp { class, .. } | MainRole::MxmlModule { class, .. } => {
                self.styles_text(class, units)
            }
            MainRole::Css { stem } => self.styles_text(stem, units),
            MainRole::MxmlComponent { .. } | MainRole::As => None,
        };
        let styles_roots = styles_body
            .as_ref()
            .map_or_else(Vec::new, |body| styles_dep_roots(&body.code));
        let mut bundle_names = collected_bundles(units, &owned_config);
        if let Some(swc) = &self.swc {
            let (accessibility, harvested_bundles) = harvested_metadata(swc, units, &styles_roots);
            if !accessibility.is_empty() {
                owned_config.accessibility = accessibility;
            }
            for name in harvested_bundles {
                if !bundle_names.contains(&name) {
                    bundle_names.push(name);
                }
            }
            bundle_names.sort();
            bundle_names.dedup();
        }
        let config = &owned_config;
        let mut batch: Vec<(String, String, bool)> = Vec::new();
        match role {
            MainRole::MxmlApp {
                package,
                class,
                bindings,
                watcher_chains,
            } => mxml_batch(
                config,
                &bundle_names,
                package,
                class,
                *bindings,
                watcher_chains.as_ref(),
                "mx.managers.SystemManager",
                LoaderKind::SystemManager,
                styles_body,
                &mut batch,
            ),
            MainRole::MxmlModule {
                package,
                class,
                bindings,
                watcher_chains,
            } => mxml_batch(
                config,
                &bundle_names,
                package,
                class,
                *bindings,
                watcher_chains.as_ref(),
                "mx.core.FlexModuleFactory",
                LoaderKind::ModuleFactory,
                styles_body,
                &mut batch,
            ),
            MainRole::MxmlComponent {
                package,
                class,
                bindings,
                watcher_chains,
            } => component_batch(
                config,
                &bundle_names,
                package,
                class,
                *bindings,
                watcher_chains.as_ref(),
                &mut batch,
            ),
            MainRole::Css { stem } => {
                css_batch(config, &bundle_names, stem, styles_body, &mut batch);
            }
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

/// Styles + FlexInit + loader subclass for an MXML loader root.
/// `base`/`kind` select the Application vs Module flavor.
#[allow(
    clippy::too_many_arguments,
    reason = "flat batch parameters mirroring the PreLink codegen inputs; a params struct would scatter the call sites"
)]
fn mxml_batch(
    config: &PreLinkConfig,
    bundle_names: &[String],
    package: &str,
    class: &str,
    bindings: bool,
    watcher_chains: Option<&Vec<(usize, Vec<String>)>>,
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
                fonts: config.fonts.clone(),
                frames: config.frames.clone(),
                preloader: Some("mx.preloaders.SparkDownloadProgressBar".to_string()),
                preloader_import: Some("mx.preloaders.SparkDownloadProgressBar".to_string()),
                compatibility_version: config.compatibility_version.clone(),
            }),
            true,
        ));
    }
    if bindings {
        push_watcher_unit(package, class, watcher_chains, batch);
    }
}

/// Bundle info (+ watcher setup with bindings) for a component root.
fn component_batch(
    config: &PreLinkConfig,
    bundle_names: &[String],
    package: &str,
    class: &str,
    bindings: bool,
    watcher_chains: Option<&Vec<(usize, Vec<String>)>>,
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
        push_watcher_unit(package, class, watcher_chains, batch);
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
                fonts: config.fonts.clone(),
                frames: config.frames.clone(),
                preloader: None,
                preloader_import: Some("mx.preloaders.SparkDownloadProgressBar".to_string()),
                compatibility_version: config.compatibility_version.clone(),
            }),
            true,
        ));
    }
}
