//! Resource-bundle library inputs (`-include-resource-bundles` +
//! `-locale`): the `.properties` files archived under
//! `locale/<locale>/<bundle-path>.properties`
//! (`CompcPreLink.processResourceBundles`) and the library-SWC scripts
//! the generated bundle classes depend on (`mx.resources.ResourceBundle`
//! closure, pulled from the flexlib library path like Java's
//! dependency walker).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

use flex_swc::{LIBRARY_SWF, SwcArchive, library_script_payloads};

use super::Unit;
use super::export::file_modtime;
use crate::args::CompcArgs;
use crate::assets::ExtraFile;
use crate::config::Config;
use crate::roots;

/// The `.properties` files to add to the archive, one per
/// (bundle, locale) pair that resolves.
pub(super) fn archive_files(args: &CompcArgs, config: &Config) -> Result<Vec<ExtraFile>, String> {
    let mut names: Vec<String> = args.include_resource_bundles.clone();
    names.sort();
    names.dedup();
    let mut out = Vec::new();
    for name in &names {
        let rel = roots::bundle_rel_path(name);
        let mut found = false;
        for locale in &config.locales {
            let Some(path) = roots::bundle_source(args, locale, name) else {
                continue;
            };
            found = true;
            let bytes = std::fs::read(&path)
                .map_err(|e| format!("could not read resource bundle '{}': {e}", path.display()))?;
            out.push(ExtraFile {
                name: format!("locale/{locale}/{rel}.properties"),
                bytes,
                modtime: file_modtime(&path),
            });
        }
        if !found {
            return Err(format!(
                "could not find source for resource bundle {}.",
                roots::to_colon(name)
            ));
        }
    }
    Ok(out)
}

/// Framework/SWC scripts needed by generated resource-bundle classes:
/// the dependency closure of `mx.resources.ResourceBundle` over the
/// flexlib library path (first-newest winner, copied verbatim from the
/// owning SWC: catalog script metadata + library.swf ABC payload).
pub(super) fn dependency_units(args: &CompcArgs, config: &Config) -> Vec<Unit> {
    if args.include_resource_bundles.is_empty() || config.locales.is_empty() {
        return Vec::new();
    }
    let libs = Path::new(&config.flexlib).join("libs");
    if !libs.is_dir() {
        return Vec::new();
    }
    let Ok(libpath) = flex_compiler_core::SwcLibpath::load_flat(&[libs]) else {
        return Vec::new();
    };
    let mut queue: VecDeque<String> = VecDeque::new();
    queue.push_back("mx.resources:ResourceBundle".to_string());
    let mut seen_defs: HashSet<String> = HashSet::new();
    let mut seen_scripts: HashSet<(String, String)> = HashSet::new();
    let mut out = Vec::new();
    while let Some(def) = queue.pop_front() {
        if !seen_defs.insert(def.clone()) {
            continue;
        }
        let Some(owner) = libpath.lookup_def(&def) else {
            continue;
        };
        let key = (owner.swc_location.clone(), owner.script_name.clone());
        if !seen_scripts.insert(key) {
            continue;
        }
        let Ok(archive) = SwcArchive::open(Path::new(&owner.swc_location)) else {
            continue;
        };
        let Ok(catalog) = archive.parse_catalog() else {
            continue;
        };
        let Some(library) = catalog.libraries.get(&owner.library_path) else {
            continue;
        };
        let Some(script) = library.scripts.iter().find(|s| s.name == owner.script_name) else {
            continue;
        };
        let deps: Vec<(String, String)> = script
            .deps
            .iter()
            .map(|dep| (dep.id.clone(), dep.dep_type.clone().unwrap_or_default()))
            .collect();
        let payloads: HashMap<String, Vec<u8>> = archive
            .library_bytes(LIBRARY_SWF)
            .map_or_else(Vec::new, library_script_payloads)
            .into_iter()
            .collect();
        out.push(Unit {
            script_name: script.name.clone(),
            defs: script.defs.clone(),
            inheritance: Vec::new(),
            checksum: script.signature_checksum,
            modtime: script.modtime,
            deps: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            catalog_deps: Some(deps.clone()),
            abc: payloads.get(&script.name).cloned(),
            has_font_embed: false,
            font_faces: Vec::new(),
        });
        for (id, _) in deps {
            queue.push_back(id);
        }
    }
    out
}
