//! `CatalogWriter` render for the re-export path
//! (`Swc.save` version/feature adjustments plus
//! `CatalogWriter.write`), built through the XML printer in
//! the spaced style (see `write/shared.rs`).

use std::collections::HashSet;

use super::shared::Tokens;

use super::ordered_catalog::{
    OrderedCatalog, OrderedLibrary, OrderedScript, digests_in_recorded_order,
};
use super::shared;

/// Render the replacement `catalog.xml` for a read-then-saved
/// SWC (library version forced to 1.2, flex version/build to
/// the compiler's, feature flags only ever set; elements in
/// recorded (parsed) order, first occurrence wins on duplicate
/// keys). `files` is the writer-order
/// `(name, mod)` list from [`ExportArchive::writer_files`];
/// `archive_file_count` is the unfiltered map size behind the
/// `feature-files` adjustment. Returns the duplicated script
/// name on the writer's `ScriptUsedMultipleTimes` throw.
pub fn render_export_catalog(
    catalog: &OrderedCatalog,
    files: &[(String, i64)],
    archive_file_count: usize,
) -> Result<String, String> {
    // writeVersions (lib/flex/build forced by Swc.save).
    let minimum = catalog
        .versions
        .minimum_version
        .as_deref()
        .unwrap_or("null");
    let mut sections = vec![shared::versions(minimum)];
    // writeFeatures with save() adjustments.
    let f = &catalog.features;
    let mut feature_flags = 0u8;
    if f.debug {
        feature_flags |= shared::F_DEBUG;
    }
    if f.script_deps {
        feature_flags |= shared::F_SCRIPT_DEPS;
    }
    if f.external_deps {
        feature_flags |= shared::F_EXTERNAL_DEPS;
    }
    if f.components || !catalog.components.is_empty() {
        feature_flags |= shared::F_COMPONENTS;
    }
    if f.files || archive_file_count > 0 {
        feature_flags |= shared::F_FILES;
    }
    sections.push(shared::features(feature_flags));
    if let Some(components) = render_components(catalog) {
        sections.push(components);
    }
    if !catalog.libraries.is_empty() {
        let mut seen: HashSet<&str> = HashSet::new();
        let mut libraries = Vec::new();
        for lib in &catalog.libraries {
            if seen.insert(lib.path.as_str()) {
                libraries.push(render_library(lib)?);
            }
        }
        sections.push(shared::container("libraries", &[], &libraries, 2));
    }
    if archive_file_count > 0 {
        let files: Vec<Tokens> = files
            .iter()
            .filter(|(name, _)| {
                name != crate::archive::CATALOG_XML && name != crate::archive::LIBRARY_SWF
            })
            .map(|(name, mod_millis)| shared::file(name, *mod_millis))
            .collect();
        sections.push(shared::container("files", &[], &files, 2));
    }
    Ok(shared::document(&sections))
}

fn render_components(catalog: &OrderedCatalog) -> Option<Tokens> {
    if catalog.components.is_empty() {
        return None;
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut components = Vec::new();
    for c in catalog
        .components
        .iter()
        .filter(|c| seen.insert(c.class_name.as_str()))
    {
        let mut attrs = vec![shared::pair("className", &c.class_name)];
        if let Some(v) = &c.name {
            attrs.push(shared::pair("name", v));
        }
        if let Some(v) = &c.uri {
            attrs.push(shared::pair("uri", v));
        }
        if let Some(v) = &c.icon {
            attrs.push(shared::pair("icon", v));
        }
        if let Some(v) = &c.docs {
            attrs.push(shared::pair("docs", v));
        }
        if let Some(v) = &c.preview {
            attrs.push(shared::pair("preview", v));
        }
        components.push(shared::empty("component", &attrs));
    }
    Some(shared::container("components", &[], &components, 2))
}

fn render_library(lib: &OrderedLibrary) -> Result<Tokens, String> {
    let mut script_names: HashSet<&str> = HashSet::new();
    let mut children: Vec<Tokens> = Vec::new();
    for script in &lib.scripts {
        if !script_names.insert(script.name.as_str()) {
            return Err(script.name.clone());
        }
        // Definitions: sorted, deduplicated (sorted order is the
        // contract; the comparator alphabet is not).
        let mut defs: Vec<&str> = script.defs.iter().map(String::as_str).collect();
        defs.sort_unstable();
        defs.dedup();
        let mut script_children: Vec<Tokens> = defs.iter().map(|def| shared::def(def)).collect();
        script_children.extend(render_deps(script));
        children.push(shared::script(
            &script.name,
            script.modtime,
            script.signature_checksum,
            &script_children,
        ));
    }
    if let Some(metadata) = render_metadata(lib) {
        children.push(metadata);
    }
    if let Some(digests) = render_digests(lib) {
        children.push(digests);
    }
    Ok(shared::library(&lib.path, &children))
}

fn render_deps(script: &OrderedScript) -> Vec<Tokens> {
    // Type groups in first-seen order (null type included); deps
    // per type in recorded order, first occurrence wins.
    let mut type_order: Vec<Option<&str>> = Vec::new();
    for (ty, _) in &script.deps {
        if !type_order.contains(&ty.as_deref()) {
            type_order.push(ty.as_deref());
        }
    }
    let mut out = Vec::new();
    for ty in type_order {
        let mut seen: HashSet<&str> = HashSet::new();
        for (t, id) in &script.deps {
            if t.as_deref() == ty && seen.insert(id.as_str()) {
                out.push(shared::dep(id, ty.unwrap_or("null")));
            }
        }
    }
    out
}

fn render_metadata(lib: &OrderedLibrary) -> Option<Tokens> {
    if lib.metadata_insertions.is_empty() {
        return None;
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let metadata: Vec<Tokens> = lib
        .metadata_insertions
        .iter()
        .filter(|name| seen.insert(name.as_str()))
        .map(|name| shared::metadata(name))
        .collect();
    if metadata.is_empty() {
        return None;
    }
    Some(shared::container("keep-as3-metadata", &[], &metadata, 4))
}

fn render_digests(lib: &OrderedLibrary) -> Option<Tokens> {
    let ordered = digests_in_recorded_order(&lib.digests);
    if ordered.is_empty() {
        return None;
    }
    let digests: Vec<Tokens> = ordered
        .iter()
        .map(|d| {
            shared::digest(
                &d.digest_type,
                if d.signed { "true" } else { "false" },
                &d.value,
            )
        })
        .collect();
    Some(shared::container("digests", &[], &digests, 4))
}
