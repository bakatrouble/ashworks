//! Loader-config harvests: custom preloader class, RSL
//! required/placeholder split (`calculateUnusedRsls` mirror).

use crate::CompilationUnit;
use crate::generated::{self, LoaderData, LoaderKind, PreLinkConfig};

fn swc_basename(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

/// Flag each configured RSL row required when its SWC contributed
/// classes to the compiled units (Java `calculateUnusedRsls` over
/// `contributingSwcs`); unused rows land in `placeholderRsls`.
pub(super) fn mark_required_rsls(
    config: &mut PreLinkConfig,
    units: &[CompilationUnit],
    swc: Option<&crate::SwcLibpath>,
) {
    if config.rsls.is_empty() {
        return;
    }
    let Some(swc) = swc else {
        return;
    };
    let mut contributing: std::collections::HashSet<String> = std::collections::HashSet::default();
    for unit in units {
        for dep in &unit.dependencies {
            if let Some(owner) = swc.lookup_def(dep) {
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
) -> (
    Vec<Vec<generated::LoaderRsl>>,
    Vec<Vec<generated::LoaderRsl>>,
) {
    let mut cd: Vec<Vec<generated::LoaderRsl>> = Vec::new();
    let mut placeholder: Vec<Vec<generated::LoaderRsl>> = Vec::new();
    let mut groups: Vec<(String, bool, Vec<generated::LoaderRsl>)> = Vec::new();
    for rsl in &config.rsls {
        let row = generated::LoaderRsl {
            url: rsl.url.clone(),
            policy_file_url: rsl.policy_file_url.clone(),
            digest: rsl.digest.clone().unwrap_or_default(),
            signed: rsl.signed,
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
    swc: Option<&crate::SwcLibpath>,
) {
    for unit in units {
        if let Some(preloader) = unit.context.get("mxml.preloader") {
            config.preloader = Some(preloader.to_string());
            break;
        }
    }
    mark_required_rsls(config, units, swc);
}

/// `LoaderData` for an MXML loader root: configured preloader (or the
/// Spark default), fonts/frames from config, RSL groups split.
pub(super) fn mxml_loader_data(
    config: &PreLinkConfig,
    class: &str,
    kind: LoaderKind,
    loader: &str,
    mixins: Vec<String>,
    bundle_names: &[String],
) -> LoaderData {
    let (cd_rsls, placeholder_rsls) = loader_rsl_groups(config);
    let preloader = config
        .preloader
        .clone()
        .unwrap_or_else(|| "mx.preloaders.SparkDownloadProgressBar".to_string());
    LoaderData {
        class_name: loader.to_string(),
        kind,
        main_class: class.to_string(),
        mixins,
        locales: config.locales.clone(),
        resource_bundles: bundle_names.to_vec(),
        fonts: config.fonts.clone(),
        frames: config.frames.clone(),
        preloader: Some(preloader.clone()),
        preloader_import: Some(preloader),
        compatibility_version: config.compatibility_version.clone(),
        cd_rsls,
        placeholder_rsls,
        rsls: config.runtime_urls.clone(),
    }
}
