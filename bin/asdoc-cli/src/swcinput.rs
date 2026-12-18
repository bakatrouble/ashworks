//! SWC library inputs for `asdoc`: `-compiler.library-path` and
//! `-compiler.external-library-path` entries loaded through
//! `flex-swc` (`SwcArchive` + catalog parse), mirroring
//! `AsDocAPI.createTopLevelXML`'s `CompilerSwcContext.load`
//! (`AsDocAPI.java:301-315`).
//!
//! What the audit shows Java does with these SWCs: they are type
//! and dependency context for compiling the documented sources (and
//! the ABC supplies inherited members to the HTML). SWC catalogs
//! carry class/def names, dependency edges and metadata names — no
//! doc comments (see `SwcCatalog` in `flex-swc`). So this port
//! loads and parses the SWCs, exposes their class lists honestly
//! (`class_names`), and never fabricates docs for SWC-only classes:
//! a `-doc-classes` entry with no source still fails with the
//! reference `could not find source for class …` error, exactly as
//! `SwcAPI.setupClasses` does before SWCs are loaded.
//!
//! Loading is split into a pure per-SWC harvest (zip + catalog +
//! `library.swf` member tables, no shared state) and a serial
//! merge in entry order (FLEX-235): targets resolve serially in
//! entry order, pure loads run concurrently indexed by target,
//! and the merge replays them in that same order —
//! `merge_member_tables` keeps the first entry per class/member,
//! `loaded` stays in entry order, and the lowest-index load
//! error wins, exactly as the serial loop behaved.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use flex_swc::{SwcArchive, parse_catalog_xml};

/// Resolved SWC inputs: loaded catalogs and their union of class
/// names (dotted, from `<def>` entries and `<component>`s), plus
/// split ABC member tables (used only for ASC-context builtin
/// types — see `builtins`).
#[derive(Debug, Default, Clone)]
pub struct SwcInputs {
    /// Canonical-ish locations of loaded SWCs, in load order.
    pub loaded: Vec<String>,
    /// Dotted class names known to the loaded SWC catalogs.
    pub class_names: HashSet<String>,
    /// Split instance/static member tables from the loaded SWCs.
    pub member_tables: flex_swc::LibraryMemberTables,
}

/// Load error: the formatted `unable to load SWC …` diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwcLoadError {
    pub message: String,
}

/// One SWC's pure harvest, before the serial merge: raw catalog
/// class names (dot/colon indexing happens at merge time, as in
/// the serial loop), split member tables, and its location.
#[derive(Debug)]
struct LoadedSwc {
    class_names: Vec<String>,
    tables: flex_swc::LibraryMemberTables,
    location: String,
}

/// Load every SWC referenced by `entries` (files, exploded-SWC
/// directories holding `catalog.xml`, or directories scanned one
/// level for `*.swc` skipping `*-generated.swc`, as in
/// `SwcCache.getSwcGroup`).
pub fn load(entries: &[String]) -> Result<SwcInputs, SwcLoadError> {
    load_with_pool(entries, &crate::parpool::ParPool::new())
}

fn load_with_pool(
    entries: &[String],
    pool: &crate::parpool::ParPool,
) -> Result<SwcInputs, SwcLoadError> {
    let mut targets: Vec<PathBuf> = Vec::new();
    for entry in entries {
        targets.extend(resolve_group(entry));
    }
    let harvested: Vec<Result<LoadedSwc, SwcLoadError>> =
        pool.map(&targets, |target| load_one_pure(target));
    merge_loaded(harvested)
}

/// Serial replay of the pure harvests in entry order: class
/// names index into the union set, member tables merge
/// first-wins per class/member, locations append in entry
/// order, and the first (lowest-index) error aborts — the
/// serial loop's exact observable behaviour.
fn merge_loaded(
    harvested: Vec<Result<LoadedSwc, SwcLoadError>>,
) -> Result<SwcInputs, SwcLoadError> {
    let mut inputs = SwcInputs::default();
    for item in harvested {
        let one = item?;
        for name in &one.class_names {
            insert_class_name(&mut inputs.class_names, name);
        }
        flex_swc::merge_member_tables(&mut inputs.member_tables, one.tables);
        inputs.loaded.push(one.location);
    }
    Ok(inputs)
}

fn resolve_group(entry: &str) -> Vec<PathBuf> {
    let path = Path::new(entry);
    if !path.exists() {
        // `SwcCache.getSwcGroup` throws `SwcNotFound` for a missing
        // path; like the digest tool's group lookup this is not a
        // hard failure here (documented gap: reference logs/warns
        // differently per call site).
        return Vec::new();
    }
    if !path.is_dir() || path.join(flex_swc::CATALOG_XML).exists() {
        return vec![path.to_path_buf()];
    }
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(path) else {
        return out;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for candidate in paths {
        if candidate.is_dir() {
            continue;
        }
        let name = candidate
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().to_lowercase());
        #[allow(
            clippy::case_sensitive_file_extension_comparisons,
            reason = "mirrors the lowercased Java endsWith checks in SwcCache.java:216-219"
        )]
        if name.ends_with("-generated.swc") || !name.ends_with(".swc") {
            continue;
        }
        if std::fs::File::open(&candidate).is_ok() {
            out.push(candidate);
        }
    }
    out
}

/// Real catalogs carry colon-form def ids (`mx.core:UIComponent`);
/// resolution candidates are dotted — index both forms.
fn insert_class_name(set: &mut HashSet<String>, name: &str) {
    set.insert(flex_swc::names::to_dot(name));
    set.insert(flex_swc::names::to_colon(name));
}

/// Pure per-SWC load: catalog read/parse (the validating step)
/// plus the best-effort member-table harvest. Touches no shared
/// state, so targets can load concurrently.
fn load_one_pure(path: &Path) -> Result<LoadedSwc, SwcLoadError> {
    let base = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let fail = |cause: String| SwcLoadError {
        message: format!("unable to load SWC {base}: {cause}"),
    };
    let catalog_text = if path.is_dir() {
        let catalog_path = path.join(flex_swc::CATALOG_XML);
        let bytes = std::fs::read(&catalog_path)
            .map_err(|e| fail(format!("{} ({e})", catalog_path.display())))?;
        String::from_utf8(bytes).map_err(|e| fail(e.to_string()))?
    } else {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let archive = SwcArchive::open(&canonical).map_err(|e| fail(e.to_string()))?;
        let bytes = archive
            .catalog_bytes()
            .ok_or_else(|| fail(flex_swc::ArchiveError::CatalogMissing.to_string()))?;
        String::from_utf8(bytes.to_vec()).map_err(|e| fail(e.to_string()))?
    };
    let catalog = parse_catalog_xml(&catalog_text).map_err(|e| fail(e.to_string()))?;
    let mut class_names: Vec<String> = Vec::new();
    for script in catalog.libraries.values().flat_map(|l| l.scripts.iter()) {
        class_names.extend(script.defs.iter().cloned());
    }
    for component in catalog.components.values() {
        class_names.push(component.class_name.clone());
    }
    // Member tables are best-effort context (the catalog load
    // above is the validating step); undecodable payloads yield
    // an empty harvest.
    let tables = if path.is_dir() {
        std::fs::read(path.join(flex_swc::LIBRARY_SWF)).map_or_else(
            |_| flex_swc::LibraryMemberTables::default(),
            |bytes| flex_swc::member_tables_from_library_swf(&bytes),
        )
    } else {
        flex_swc::member_tables_from_swc(path).unwrap_or_default()
    };
    let location = std::fs::canonicalize(path)
        .map_or_else(|_| path.display().to_string(), |p| p.display().to_string());
    Ok(LoadedSwc {
        class_names,
        tables,
        location,
    })
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "unit tests: fail loudly on bugs"
    )]

    use super::*;

    fn loaded(name: &str, sup: Option<&str>) -> LoadedSwc {
        let mut tables = flex_swc::LibraryMemberTables::default();
        if let Some(sup) = sup {
            tables.supers.insert("p.C".to_string(), sup.to_string());
        }
        LoadedSwc {
            class_names: vec![name.to_string()],
            tables,
            location: name.to_string(),
        }
    }

    fn failed(name: &str) -> Result<LoadedSwc, SwcLoadError> {
        Err(SwcLoadError {
            message: format!("unable to load SWC {name}: boom"),
        })
    }

    #[test]
    fn merge_replays_entry_order_first_super_wins() {
        let inputs = merge_loaded(vec![
            Ok(loaded("p.A", Some("p.First"))),
            Ok(loaded("p.B", Some("p.Second"))),
            Ok(loaded("p.C", Some("p.Third"))),
        ])
        .unwrap();
        // Class-name union indexes both dotted and colon forms.
        assert!(inputs.class_names.contains("p.A"));
        assert!(inputs.class_names.contains("p:A"));
        // Locations stay in entry order.
        assert_eq!(inputs.loaded, ["p.A", "p.B", "p.C"]);
        // Member tables merge first-wins per class (`p.C`).
        assert_eq!(
            inputs.member_tables.supers.get("p.C").map(String::as_str),
            Some("p.First")
        );
    }

    #[test]
    fn merge_replays_lowest_index_error() {
        let err = merge_loaded(vec![
            Ok(loaded("p.A", None)),
            failed("bad1.swc"),
            failed("bad2.swc"),
        ])
        .unwrap_err();
        assert_eq!(err.message, "unable to load SWC bad1.swc: boom");
    }
}
