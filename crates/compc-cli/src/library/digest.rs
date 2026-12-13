//! Java `CompcPreLink` root-class digest (`codegenRootClass`):
//! SHA-256 hex over the sorted-ascending decimal concatenation of
//! signature checksums of the dep-closure units compiled before
//! the PreLink pass (all dep kinds, factory excluded). When the
//! library carries fonts the root class IS the generated
//! FlexModuleFactory (`_{digest}_mx_core_FlexModuleFactory`);
//! otherwise it is the RSL Sprite root (`_{digest}_flash_display_Sprite`).
//!
//! Selection is gated off: embed-generated units' checksums are
//! not available at root-naming time in the current build shape
//! (the root source feeds the same Driver compile that produces
//! them), and the Sprite-base factory emitter is payload-owned.
//! Activation conditions are pinned in
//! `/tmp/opencode/lr76/factory-digest-search2.md`.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use flex_swc::{CatalogScript, SwcArchive, compute_sha256_hex};

/// Whether the fonts-present factory root variant is active.
/// Gated off until embed-unit checksums are available at naming
/// time and the payload Sprite-base factory emitter lands.
pub(crate) const FACTORY_ROOT_ENABLED: bool = false;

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

/// Root class name selection: factory variant only when enabled
/// and fonts are present; the Sprite name otherwise (the current
/// fabricated-corpus behavior, bit-identical).
#[must_use]
pub fn select_root_name(sprite_name: String, factory_digest: &str, fonts_present: bool) -> String {
    if FACTORY_ROOT_ENABLED && fonts_present {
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
    let mut scripts = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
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
