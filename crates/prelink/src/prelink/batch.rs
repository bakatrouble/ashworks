//! Generated-unit batches per main-unit role (`flex2.tools.PreLink` batch).

use super::DependencyPreLink;
use super::extra_units;
use super::flexinit_harvest::{FlexInitHarvest, harvested_flex_init};
use super::fonts_harvest::collected_fonts;
use super::harvest::{
    as_factory, collected_bundles, css_batch, extend_mixins, harvest_roots, harvested_metadata,
    loader_mixins, parse_watcher_chains, push_watcher_unit,
};
use super::main_role::MainRole;
use super::rsl_harvest::{harvest_loader_config, mxml_loader_data};
use super::styles_unit::push_styles_unit;
use crate::codegen::{self, FlexInitData, LoaderKind, PreLinkConfig, ResourceModuleData};
use ash_resolve::CompilationUnit;
use ash_resolve::GeneratedKind;

/// One generated batch entry: `(source name, code, save-generated
/// rename?, creation-site kind)`.
pub(super) type GeneratedBatch = Vec<(String, String, bool, GeneratedKind)>;

impl DependencyPreLink {
    /// The `(link-name, code, save-generated-rename?)` batch for a role.
    pub(super) fn generated_batch(
        &mut self,
        role: &MainRole,
        units: &[CompilationUnit],
    ) -> GeneratedBatch {
        let (
            owned_config,
            bundle_names,
            mixin_hits,
            styles_output,
            flex_init_harvest,
            external_bundles,
        ) = self.harvest_inputs(role, units);
        let config = &owned_config;
        let mut batch: GeneratedBatch = Vec::new();
        match role {
            MainRole::MxmlLoader {
                package,
                class,
                bindings,
                watcher_chains,
                factory_class,
            } => mxml_batch(
                config,
                &bundle_names,
                package,
                class,
                *bindings,
                watcher_chains.as_ref(),
                factory_class,
                LoaderKind::Named(factory_class.clone()),
                styles_output,
                &mixin_hits,
                &flex_init_harvest,
                &external_bundles,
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
                css_batch(config, &bundle_names, stem, styles_output, &mut batch);
            }
            MainRole::As { window } => {
                as_factory(config, &bundle_names, window.as_deref(), &mut batch);
            }
        }
        push_secondary_watchers(role, units, &mut batch);
        extra_units::push(units, &mut batch);
        if !config.include_resource_bundles.is_empty() {
            batch.push((
                "GeneratedResourceModule.as".to_string(),
                codegen::emit_resource_module(&ResourceModuleData {
                    class_name: "GeneratedResourceModule".to_string(),
                    locales: config.locales.clone(),
                    bundles: config.include_resource_bundles.clone(),
                }),
                false,
                GeneratedKind::OtherGenerated,
            ));
        }
        batch
    }

    /// Harvest inputs for one batch: owned config, sorted bundle
    /// names, round-1 `[Mixin]` hits (loader source injects once, so
    /// the first batch's hits are the effective snapshot), styles body,
    /// and (loader roots only) the FlexInit effect/style harvest.
    fn harvest_inputs(
        &mut self,
        role: &MainRole,
        units: &[CompilationUnit],
    ) -> (
        PreLinkConfig,
        Vec<String>,
        Vec<String>,
        Option<codegen::StylesOutput>,
        FlexInitHarvest,
        Vec<String>,
    ) {
        let mut owned_config = self.config.clone();
        for font in collected_fonts(units) {
            if !owned_config.fonts.contains(&font) {
                owned_config.fonts.push(font);
            }
        }
        harvest_loader_config(&mut owned_config, units, self.swc.as_ref());
        // Seed harvest roots with the compiled-`_Styles` references (`styles_dep_roots`).
        let styles_output = match role {
            MainRole::MxmlLoader { class, .. } => self.styles_text(class, units),
            MainRole::Css { stem } => self.styles_text(stem, units),
            MainRole::MxmlComponent { .. } | MainRole::As { .. } => None,
        };
        // Generated embed-class imports are not in `root_deps` yet; seed
        // them so the SWC metadata harvest sees the first-batch snapshot.
        let mut styles_roots = harvest_roots(styles_output.as_ref(), &owned_config.include_classes);
        styles_roots.extend(codegen::embed_class_import_roots(units));
        // The generated FlexInit is in the reference inventory before
        // `processInitClass`/`processResourceBundleNames` run
        // (`PreLink.java:1014,848-857`), and its services block imports
        // `mx.messaging.config.ServerConfig` plus every configured
        // channel class (`PreLink.java:888-889` `getImports()`), so
        // those units' `[Mixin]`/`[ResourceBundle]` metadata lands in
        // the loader lists. The port generates FlexInit in this same
        // batch, after the harvest snapshot — seed its services
        // imports the same way `styles_dep_roots` seeds `_Styles`.
        if let Some(services) = &owned_config.services {
            styles_roots.extend(codegen::services_harvest_roots(services));
        }
        let mut bundle_names = collected_bundles(units, &owned_config);
        let mut mixin_hits: Vec<String> = Vec::new();
        let mut flex_init_harvest = FlexInitHarvest::default();
        if let Some(swc) = &self.swc {
            let (accessibility, harvested_bundles, hits, aliases) =
                harvested_metadata(swc, units, &styles_roots, self.jobs);
            mixin_hits = hits;
            if !accessibility.is_empty() {
                owned_config.accessibility = accessibility;
            }
            if !aliases.is_empty() {
                owned_config.remote_aliases = aliases;
            }
            for name in harvested_bundles {
                if !bundle_names.contains(&name) {
                    bundle_names.push(name);
                }
            }
            bundle_names.sort();
            bundle_names.dedup();
            // FlexInit harvest (Java `processInitClass` union) runs only
            // for loader roots — the only roles whose main unit carries a
            // `FlexInit` extra class (`PreLink.java:1046-1063`); CSS/AS/
            // component batches never consult it.
            if matches!(role, MainRole::MxmlLoader { .. }) {
                flex_init_harvest = harvested_flex_init(swc, units, &styles_roots);
            }
        }
        // External bundle set (`PreLink.processResourceBundleNames`
        // external arm, PreLink.java:848-865): the FlexInit metadata
        // input, computed over this batch's unit inventory.
        let external_bundles =
            super::rsl_harvest::external_resource_bundles(units, &owned_config.externs);
        (
            owned_config,
            bundle_names,
            mixin_hits,
            styles_output,
            flex_init_harvest,
            external_bundles,
        )
    }
}

/// Watcher-setup units for every compiled MXML unit carrying bindings
/// other than the main unit (whose role batch already minted its own).
/// Java generates the util per bindable host unit at that unit's
/// generate time (`DataBindingExtension.java:153-160`,
/// `generateWatcherSetupUtilClasses` `:966-988`), then
/// `CompilerAPI.addGeneratedSources` registers it as a generated
/// source of the host unit (`CompilerAPI.java:3497-3535`) — a
/// packaged component pulled in by the host is a host unit like any
/// other, not only the compile target. The generation event rides
/// on the unit context (`mxml.has_bindings` + `mxml.class` +
/// `mxml.watcher_chains`, recorded at MXML generate), so no unit's
/// generated text is re-derived here.
fn push_secondary_watchers(role: &MainRole, units: &[CompilationUnit], batch: &mut GeneratedBatch) {
    let main: Option<(String, String)> = match role {
        MainRole::MxmlLoader { package, class, .. }
        | MainRole::MxmlComponent { package, class, .. } => Some((package.clone(), class.clone())),
        MainRole::Css { .. } | MainRole::As { .. } => None,
    };
    for unit in units {
        if unit.context.get("mxml.has_bindings") != Some("true") {
            continue;
        }
        let Some(raw) = unit.context.get("mxml.class") else {
            continue;
        };
        let (package, class) = {
            let qname = ash_ids::QName::parse_dotted(raw);
            (
                qname.package().as_str().to_string(),
                qname.local().as_str().to_string(),
            )
        };
        if main.as_ref() == Some(&(package.clone(), class.clone())) {
            continue;
        }
        let chains = unit
            .context
            .get("mxml.watcher_chains")
            .and_then(parse_watcher_chains);
        push_watcher_unit(&package, &class, chains.as_ref(), batch);
    }
}

/// Styles + FlexInit + loader subclass for an MXML loader root.
/// `base`/`kind` select the Application vs Module flavor.
#[expect(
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
    styles_text: Option<codegen::StylesOutput>,
    extra_mixins: &[String],
    flex_init_harvest: &FlexInitHarvest,
    external_bundles: &[String],
    batch: &mut GeneratedBatch,
) {
    let styles = codegen::styles_class(class);
    push_styles_unit(config, styles_text, class, true, batch);
    let flex_init = codegen::flex_init_class(class);
    // Empty config lists fall back to the harvested closure, then to
    // the SDK's application defaults (hermetic/no-SWC compiles).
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
    let effect_triggers =
        if config.effect_triggers.is_empty() && !flex_init_harvest.effect_triggers.is_empty() {
            flex_init_harvest.effect_triggers.clone()
        } else {
            or_default(&config.effect_triggers, codegen::DEFAULT_EFFECT_TRIGGERS)
        };
    let inheriting_styles =
        if config.inheriting_styles.is_empty() && !flex_init_harvest.inheriting_styles.is_empty() {
            flex_init_harvest.inheriting_styles.clone()
        } else if config.inheriting_styles.is_empty() {
            codegen::DEFAULT_INHERITING_STYLES
                .iter()
                .map(|s| (*s).to_string())
                .collect()
        } else {
            config.inheriting_styles.clone()
        };
    batch.push((
        codegen::flex_init_source(class),
        codegen::emit_flex_init(&FlexInitData {
            class_name: flex_init.clone(),
            effect_triggers,
            remote_aliases: or_default(&config.remote_aliases, codegen::DEFAULT_REMOTE_ALIASES),
            services: config.services.clone(),
            accessibility: if config.accessibility.is_empty() {
                codegen::DEFAULT_ACCESSIBILITY
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect()
            } else {
                config.accessibility.clone()
            },
            inheriting_styles,
            compatibility_version: None,
            debug: config.debug,
            main_class: class.to_string(),
            external_resource_bundles: external_bundles.to_vec(),
        }),
        true,
        GeneratedKind::FlexInit,
    ));
    if config.generate_frame_loader {
        let loader = codegen::loader_class(class, base);
        let mixins = extend_mixins(loader_mixins(Some(&flex_init), &styles), extra_mixins);
        let loader_kind = match &kind {
            LoaderKind::SystemManager => GeneratedKind::SystemManagerLoader,
            // [Frame(factoryClass)] loaders: the SystemManager factory
            // stamps as such; any other named factory is a module factory.
            LoaderKind::Named(name) if name == "mx.managers.SystemManager" => {
                GeneratedKind::SystemManagerLoader
            }
            LoaderKind::ModuleFactory | LoaderKind::Named(_) => GeneratedKind::ModuleFactoryLoader,
            // Unreachable from the MXML batch callers (app/module only);
            // kept verbatim-free like the pre-kind name rules.
            LoaderKind::SpriteFactory => GeneratedKind::OtherGenerated,
        };
        batch.push((
            codegen::loader_source(&loader),
            codegen::emit_loader(&mxml_loader_data(
                config,
                class,
                kind,
                &loader,
                mixins,
                bundle_names,
            )),
            true,
            loader_kind,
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
    batch: &mut GeneratedBatch,
) {
    if !config.locales.is_empty() {
        batch.push((
            codegen::BUNDLE_INFO_SOURCE.to_string(),
            codegen::emit_resource_bundle_info(&config.locales, bundle_names),
            true,
            GeneratedKind::BundleInfo,
        ));
    }
    if bindings {
        push_watcher_unit(package, class, watcher_chains, batch);
    }
}
