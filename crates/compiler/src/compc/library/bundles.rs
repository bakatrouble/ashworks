//! Resource-bundle library inputs (`-include-resource-bundles` +
//! `-locale`): the `.properties` files archived under
//! `locale/<locale>/<bundle-path>.properties`
//! (`CompcPreLink.processResourceBundles`) and the library-SWC scripts
//! the generated bundle classes depend on (`mx.resources.ResourceBundle`
//! closure, pulled from the flexlib library path like Java's
//! dependency walker).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;
use ash_swc::{LIBRARY_SWF, SwcArchive, library_script_payloads};

use super::Unit;
use super::bundle_props;
use super::export::file_modtime;
use crate::compc::args::CompcInvocation;
use crate::compc::assets::ExtraFile;
use crate::compc::config::Config;
use crate::compc::error::CompcError;
use crate::compc::roots;

/// The `.properties` files to add to the archive, one per
/// (bundle, locale) pair that resolves.
pub(super) fn archive_files(
    args: &CompcInvocation,
    config: &Config,
) -> Result<Vec<ExtraFile>, CompcError> {
    let mut names: Vec<String> = args.include_resource_bundles.clone();
    names.sort();
    names.dedup();
    let mut out = Vec::new();
    let mut directive_blocks = Vec::new();
    for name in &names {
        let rel = roots::bundle_rel_path(name);
        let mut found = false;
        for locale in &config.locales {
            let Some(path) = roots::bundle_source(args, locale, name) else {
                continue;
            };
            found = true;
            let bytes = std::fs::read(&path).map_err(|e| {
                CompcError::line(
                    DiagnosticBlock::pathless_error(format!(
                        "could not read resource bundle '{}': {e}",
                        path.display()
                    ))
                    .with_code(ReportedCode::ResourceBundle),
                )
            })?;
            // `PropertyText.load` directive validation (raw rows render
            // through the lib.rs Err convention for preformatted
            // compiler errors).
            let text = String::from_utf8_lossy(&bytes);
            let dir = path.parent().unwrap_or(Path::new(""));
            let directives =
                bundle_props::validate_directives(&text, &path.display().to_string(), dir);
            directive_blocks.extend(directives.blocks);
            out.push(ExtraFile {
                name: format!("locale/{locale}/{rel}.properties"),
                bytes,
                modtime: file_modtime(&path),
            });
            // Resolvable `Embed(...)` assets archive next to the
            // properties file (`I18nCompiler.java:219-241`):
            // `locale/<locale>/[<bundle-relative-dir>/]<original>`
            // with the resolved file's bytes.
            let rel_prefix = match rel.rsplit_once('/') {
                Some((parent, _)) => format!("{parent}/"),
                None => String::new(),
            };
            for source in &directives.embeds {
                let original = source
                    .split('#')
                    .next()
                    .unwrap_or(source)
                    .replace('\\', "/");
                let candidate = Path::new(&original);
                let resolved = if candidate.is_absolute() {
                    candidate.to_path_buf()
                } else if dir.join(candidate).is_file() {
                    dir.join(candidate)
                } else {
                    candidate.to_path_buf()
                };
                let Ok(asset_bytes) = std::fs::read(&resolved) else {
                    continue;
                };
                let name = format!("locale/{locale}/{rel_prefix}{original}");
                if !out.iter().any(|f| f.name == name) {
                    out.push(ExtraFile {
                        name,
                        bytes: asset_bytes,
                        modtime: file_modtime(&resolved),
                    });
                }
            }
        }
        if !found {
            return Err(CompcError::line(
                DiagnosticBlock::pathless_error(format!(
                    "could not find source for resource bundle {}.",
                    roots::to_colon(name)
                ))
                .with_code(ReportedCode::ResourceBundle),
            ));
        }
    }
    if !directive_blocks.is_empty() {
        return Err(CompcError::raw(directive_blocks));
    }
    Ok(out)
}

/// Directories the closure walker scans: the configured
/// library-path (`flex-config.xml` lists `libs`, `libs/mx`,
/// `locale/{locale}`), relative elements resolved under the
/// flexlib, `{locale}` expanded per configured locale.
/// Falls back to `<flexlib>/libs`.
fn library_dirs(config: &Config) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let push_dir = |dirs: &mut Vec<PathBuf>, path: PathBuf| {
        if path.is_dir() && !dirs.contains(&path) {
            dirs.push(path);
        }
    };
    for element in &config.library_path {
        let expanded: Vec<String> = if element.contains("{locale}") {
            config
                .locales
                .iter()
                .map(|locale| element.replace("{locale}", locale))
                .collect()
        } else {
            vec![element.clone()]
        };
        for entry in expanded {
            if entry.contains('{') {
                continue;
            }
            let path = PathBuf::from(&entry);
            let resolved = if path.is_absolute() {
                path
            } else {
                Path::new(&config.flexlib).join(path)
            };
            push_dir(&mut dirs, resolved);
        }
    }
    if dirs.is_empty() {
        let fallback = Path::new(&config.flexlib).join("libs");
        push_dir(&mut dirs, fallback);
    }
    dirs
}

/// Framework/SWC scripts needed by generated resource-bundle classes:
/// the dependency closure of `mx.resources.ResourceBundle` over the
/// flexlib library path (first-newest winner, copied verbatim from the
/// owning SWC: catalog script metadata + library.swf ABC payload).
pub(super) fn dependency_units(args: &CompcInvocation, config: &Config) -> Vec<Unit> {
    if args.include_resource_bundles.is_empty() || config.locales.is_empty() {
        return Vec::new();
    }
    let lib_dirs = library_dirs(config);
    if lib_dirs.is_empty() {
        return Vec::new();
    }
    let Ok(libpath) = ash_resolve::SwcLibpath::load_flat(&lib_dirs) else {
        return Vec::new();
    };
    let mut queue: VecDeque<String> = VecDeque::new();
    queue.push_back("mx.resources:ResourceBundle".to_string());
    // Valid `ClassReference("...")` imports from the bundle
    // properties join the closure seeds (`PropertyText`
    // imports fed the generated bundle class).
    for name in &args.include_resource_bundles {
        for locale in &config.locales {
            let Some(path) = roots::bundle_source(args, locale, name) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            let dir = path.parent().unwrap_or(Path::new(""));
            let found = bundle_props::validate_directives(&text, "", dir);
            for class_ref in found.class_refs {
                queue.push_back(bundle_props::to_def(&class_ref));
            }
        }
    }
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
