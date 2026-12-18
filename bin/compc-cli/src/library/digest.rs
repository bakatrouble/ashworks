//! Java `CompcPreLink` root-class digest and root-name selection
//! (`flex2/tools/CompcPreLink.java:208-269,360-405`).
//!
//! `uniqueRootClassName` is the SHA-256 hex of the sorted-ascending
//! decimal concatenation of the signature checksums of the compiled
//! dep-closure units (`CompcPreLink.java:256-267`); [`closure_digest`]
//! reproduces it over the SWC catalogs reachable from the library's
//! seeds. `codegenRootClass` prefixes that digest with `_` and picks
//! the suffix from the font-asset list (`CompcPreLink.java:364-394`):
//! `flash_display_Sprite` when no fonts, `mx_core_FlexModuleFactory`
//! otherwise. Java has no enable flag — the choice is a pure function
//! of whether the compiled units carry font assets.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use flex_swc::{CatalogScript, SwcArchive, compute_sha256_hex};

/// Digest over the all-kinds dep-closure seeded by `seeds`
/// (colon-form defs) across `catalogs` (candidate scripts from
/// flexlib SWCs and included units). Scripts without a
/// signature checksum contribute no value (Java's null guard).
#[must_use]
pub fn closure_digest(seeds: &[String], catalogs: &[CatalogScript]) -> String {
    let mut by_def: HashMap<&str, usize> = HashMap::new();
    for (index, script) in catalogs.iter().enumerate() {
        for def in &script.defs {
            by_def.entry(def.as_str()).or_insert(index);
        }
    }
    let mut seen: HashSet<usize> = HashSet::new();
    let mut stack: Vec<usize> = Vec::new();
    for seed in seeds {
        if let Some(&index) = by_def.get(seed.as_str())
            && seen.insert(index)
        {
            stack.push(index);
        }
    }
    while let Some(index) = stack.pop() {
        for (dep, _kind) in &catalogs[index].deps {
            if let Some(&next) = by_def.get(dep.as_str())
                && seen.insert(next)
            {
                stack.push(next);
            }
        }
    }
    let mut checksums: Vec<i64> = seen
        .iter()
        .filter_map(|&index| catalogs[index].signature_checksum)
        .collect();
    checksums.sort_unstable();
    let joined: String = checksums.iter().map(i64::to_string).collect();
    compute_sha256_hex(joined.as_bytes())
}

/// Whether a user source carries a font `[Embed]` (fontName /
/// fontFamily arg, or a font mimeType) — the compc-side proxy
/// for Java's DefineFont asset list at root-naming time.
#[must_use]
pub fn fonts_present_in_source(text: &str) -> bool {
    flex_as3::metadata::scrape(text).iter().any(|scraped| {
        let meta = &scraped.meta;
        meta.id == "Embed"
            && meta.args.iter().any(|(key, value)| {
                key == "fontName"
                    || key == "fontFamily"
                    || (key == "mimeType" && value.contains("font"))
            })
    })
}

/// Root class name selection (`CompcPreLink.java:364-394`): the generated
/// FlexModuleFactory name when the compiled units carry font assets, the
/// RSL Sprite name otherwise. Mirrors the Java `fonts.size()` branch;
/// there is no enable flag in the reference.
#[must_use]
pub fn select_root_name(sprite_name: String, factory_digest: &str, fonts_present: bool) -> String {
    if fonts_present {
        format!("_{factory_digest}_mx_core_FlexModuleFactory")
    } else {
        sprite_name
    }
}

/// Candidate catalogs for the closure: top-level `libs/*.swc`
/// under the flexlib (framework/spark/…; the `player/` subdir
/// holds playerglobal, whose defs stay external and uncopied).
#[must_use]
pub fn load_flexlib_catalogs(flexlib: &str) -> Vec<CatalogScript> {
    let libs = Path::new(flexlib).join("libs");
    let Ok(entries) = std::fs::read_dir(&libs) else {
        return Vec::new();
    };
    // Canonical scan order (FLEX-8): `readdir` sequence is
    // filesystem dependent and would order the closure candidates.
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    let mut scripts = Vec::new();
    for path in paths {
        if path.extension().is_none_or(|ext| ext != "swc") {
            continue;
        }
        let Ok(archive) = SwcArchive::open(&path) else {
            continue;
        };
        let Ok(catalog) = archive.parse_catalog() else {
            continue;
        };
        for library in catalog.libraries.values() {
            scripts.extend(library.scripts.iter().map(|script| {
                CatalogScript {
                    name: script.name.clone(),
                    modtime: script.modtime,
                    signature_checksum: script.signature_checksum,
                    defs: script.defs.clone(),
                    deps: script
                        .deps
                        .iter()
                        .map(|dep| (dep.id.clone(), dep.dep_type.clone().unwrap_or_default()))
                        .collect(),
                }
            }));
        }
    }
    scripts
}
