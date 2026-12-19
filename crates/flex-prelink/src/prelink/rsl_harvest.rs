//! Loader-config harvests: custom preloader class, RSL
//! required/placeholder split (`calculateUnusedRsls` mirror), and the
//! external resource-bundle set (`processResourceBundleNames`).

use crate::codegen::{self, LoaderData, LoaderKind, PreLinkConfig};
use flex_resolve::CompilationUnit;

fn swc_basename(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

/// Flag each configured RSL row required when its SWC contributed
/// classes to the compiled units (Java `calculateUnusedRsls` over
/// `contributingSwcs`); unused rows land in `placeholderRsls`.
pub(super) fn mark_required_rsls(
    config: &mut PreLinkConfig,
    units: &[CompilationUnit],
    swc: Option<&flex_resolve::SwcLibpath>,
) {
    if config.rsls.is_empty() {
        return;
    }
    let Some(swc) = swc else {
        return;
    };
    let mut contributing: std::collections::HashSet<String> = std::collections::HashSet::default();
    for unit in units {
        for dep in &unit.deps.list {
            if let Some(owner) = swc.lookup_def(&dep.name.to_string()) {
                contributing.insert(swc_basename(&owner.swc_location));
            }
        }
    }
    for rsl in &mut config.rsls {
        rsl.required = contributing.contains(&swc_basename(&rsl.swc));
    }
}

/// Split configured RSL rows into loader `cdRsls` (required) and
/// `placeholderRsls` (unused) URL groups, one group per SWC in
/// configuration order.
pub(super) fn loader_rsl_groups(
    config: &PreLinkConfig,
) -> (Vec<Vec<codegen::LoaderRsl>>, Vec<Vec<codegen::LoaderRsl>>) {
    let mut cd: Vec<Vec<codegen::LoaderRsl>> = Vec::new();
    let mut placeholder: Vec<Vec<codegen::LoaderRsl>> = Vec::new();
    let mut groups: Vec<(String, bool, Vec<codegen::LoaderRsl>)> = Vec::new();
    for rsl in &config.rsls {
        let row = codegen::LoaderRsl {
            url: rsl.url.clone(),
            policy_file_url: rsl.policy_file_url.clone(),
            digest: rsl.digest.clone().unwrap_or_default(),
            signed: rsl.signed,
            // Java `codegenRslInfoObject` looks the domain up by SWC path
            // (`PreLink.java:1503` → `getApplicationDomain(swcPath)`,
            // `RuntimeSharedLibrarySettingsConfiguration.java:189-206`).
            application_domain: codegen::rsl_application_domain(config, &rsl.swc).to_string(),
        };
        match groups.last_mut() {
            Some((swc, _, rows)) if *swc == rsl.swc => rows.push(row),
            _ => groups.push((rsl.swc.clone(), rsl.required, vec![row])),
        }
    }
    for (_, required, rows) in groups {
        if required {
            cd.push(rows);
        } else {
            placeholder.push(rows);
        }
    }
    (cd, placeholder)
}

/// Harvest the loader-config fields the generated batch needs from
/// the compiled units: custom preloader class + RSL required flags.
pub(super) fn harvest_loader_config(
    config: &mut PreLinkConfig,
    units: &[CompilationUnit],
    swc: Option<&flex_resolve::SwcLibpath>,
) {
    for unit in units {
        if let Some(preloader) = unit.context.get("mxml.preloader") {
            config.preloader = Some(preloader.to_string());
            break;
        }
    }
    for unit in units {
        if let Some(dpi) = unit.context.get("mxml.runtimeDPIProvider") {
            config.runtime_dpi_provider = Some(dpi.to_string());
            break;
        }
    }
    for unit in units {
        if let Some(splash) = unit.context.get("mxml.splashScreenImage") {
            config.splash_screen_image = Some(splash.to_string());
            break;
        }
    }
    // `@Embed(…)`-valued splash root attribute
    // (`rootAttributeEmbedNames` / `rootAttributeEmbedVars`,
    // `DocumentBuilder.java:1321-1322`).
    for unit in units {
        if let Some(name) = unit.context.get("mxml.splashScreenImage.embedName") {
            config.splash_screen_image_embed_name = Some(name.to_string());
            break;
        }
    }
    for unit in units {
        if let Some(var) = unit.context.get("mxml.splashScreenImage.embedVar") {
            config.splash_screen_image_embed_var = Some(var.to_string());
            break;
        }
    }
    harvest_loader_defaults(config, units);
    mark_required_rsls(config, units, swc);
}

/// Root application-default attributes for loader `info()` entries:
/// authored strings verbatim, except `backgroundColor`, which the
/// reference renders as `0x%X` of the parsed color value and `width`
/// percentages (omitted — they ride document `[SWF]` metadata).
fn harvest_loader_defaults(config: &mut PreLinkConfig, units: &[CompilationUnit]) {
    let get = |key: &str| {
        units
            .iter()
            .find_map(|unit| unit.context.get(key))
            .map(str::to_string)
    };
    let defaults = &mut config.loader_defaults;
    defaults.application_dpi = get("mxml.default.applicationDPI");
    defaults.background_color = get("mxml.default.backgroundColor").map(|authored| {
        flex_mxml::r#gen::color_value(&authored).map_or_else(
            || authored.clone(),
            |decimal| {
                let n = decimal.parse::<u32>().unwrap_or_default();
                format!("0x{n:X}")
            },
        )
    });
    defaults.current_state = get("mxml.default.currentState");
    defaults.frame_rate = get("mxml.default.frameRate");
    defaults.height = get("mxml.default.height");
    defaults.layout = get("mxml.default.layout");
    defaults.max_height = get("mxml.default.maxHeight");
    defaults.max_width = get("mxml.default.maxWidth");
    defaults.min_height = get("mxml.default.minHeight");
    defaults.min_width = get("mxml.default.minWidth");
    defaults.style_name = get("mxml.default.styleName");
    defaults.width = get("mxml.default.width").filter(|width| !width.trim().ends_with('%'));
}

/// `qualifiedTypeSelectors` from the compatibility version:
/// Flex 4+ qualifies type selectors; older compat versions emit
/// the legacy StyleManager imports instead. Unset/unparseable
/// versions keep the qualified default.
pub(super) fn qualified_type_selectors(config: &PreLinkConfig) -> bool {
    let Some(version) = &config.compatibility_version else {
        return true;
    };
    let major: String = version
        .trim()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    major.parse::<u32>().map_or(true, |n| n >= 4)
}

/// Configured `-compiler.preloader` class for staging (the
/// `getPreloaderClass` config arm, `flex2/tools/PreLink.java:2116-2122`):
/// trimmed, with an empty value selecting no class.
pub(super) fn configured_preloader_class(config: &PreLinkConfig) -> Option<String> {
    config
        .compiler_preloader
        .as_deref()
        .map(str::trim)
        .filter(|trimmed| !trimmed.is_empty())
        .map(str::to_string)
}

/// External resource bundle names (`PreLink.processResourceBundleNames`,
/// `flex2/tools/PreLink.java:848-865`): bundles referenced by units whose
/// first top-level definition is configured as an extern (Java compares
/// the colon-form `QName.toString()` against `configuration.getExterns()`;
/// both sides are normalized to dotted form here). Sorted set order,
/// matching the Java `TreeSet`.
#[must_use]
pub fn external_resource_bundles(units: &[CompilationUnit], externs: &[String]) -> Vec<String> {
    use std::collections::BTreeSet;
    let normalize = |name: &str| name.replace(':', ".");
    let extern_set: BTreeSet<String> = externs.iter().map(|name| normalize(name)).collect();
    let mut names: BTreeSet<String> = BTreeSet::new();
    for unit in units {
        if unit.assets.resource_bundle_history.is_empty() {
            continue;
        }
        let Some(first) = unit.defs.definitions().next() else {
            continue;
        };
        if extern_set.contains(&normalize(&first.to_string())) {
            names.extend(
                unit.assets
                    .resource_bundle_history
                    .iter()
                    .map(std::string::ToString::to_string),
            );
        }
    }
    names.into_iter().collect()
}

/// `LoaderData` for an MXML loader root: preloader class per
/// `PreLink.getPreloaderClass` (`flex2/tools/PreLink.java:2110-2129` —
/// root attribute, then configured preloader, then the version
/// default), fonts/frames from config, RSL groups split.
pub(super) fn mxml_loader_data(
    config: &PreLinkConfig,
    class: &str,
    kind: LoaderKind,
    loader: &str,
    mixins: Vec<String>,
    bundle_names: &[String],
) -> LoaderData {
    let (cd_rsls, placeholder_rsls) = loader_rsl_groups(config);
    let preloader = codegen::get_preloader_class(
        config.preloader.as_deref(),
        config.compiler_preloader.as_deref(),
        config.compatibility_version.as_deref(),
    );
    LoaderData {
        class_name: loader.to_string(),
        kind,
        main_class: class.to_string(),
        mixins,
        locales: config.locales.clone(),
        resource_bundles: bundle_names.to_vec(),
        fonts: config.fonts.clone(),
        frames: config.frames.clone(),
        preloader: preloader.clone(),
        preloader_import: preloader,
        runtime_dpi_provider_import: config.runtime_dpi_provider.clone(),
        splash_screen_image: config.splash_screen_image.clone(),
        splash_screen_image_embed_name: config.splash_screen_image_embed_name.clone(),
        splash_screen_image_embed_var: config.splash_screen_image_embed_var.clone(),
        qualified_type_selectors: qualified_type_selectors(config),
        is_library: config.is_library,
        compatibility_version: config.compatibility_version.clone(),
        cd_rsls,
        placeholder_rsls,
        rsls: config.runtime_urls.clone(),
        defaults: config.loader_defaults.clone(),
    }
}
