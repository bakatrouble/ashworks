//! `CatalogWriter` render for the re-export path
//! (`Swc.save` version/feature adjustments plus `CatalogWriter.write`).

use super::javahash::{hashmap_order, hashset_order, java_string_cmp};
use super::ordered_catalog::{OrderedCatalog, OrderedLibrary, OrderedScript, digests_in_map_order};
use super::shared;

/// Render the replacement `catalog.xml` exactly as `Swc.save` +
/// `CatalogWriter.write` do for a read-then-saved SWC (library
/// version forced to 1.2, flex version/build to the compiler's,
/// feature flags only ever set). `files` is the writer-order
/// `(name, mod)` list from [`ExportArchive::writer_files`];
/// `archive_file_count` is the unfiltered map size behind the
/// `feature-files` adjustment. Returns the duplicated script
/// name on the writer's `ScriptUsedMultipleTimes` throw.
pub fn render_export_catalog(
    catalog: &OrderedCatalog,
    files: &[(String, i64)],
    archive_file_count: usize,
) -> Result<String, String> {
    let mut out = String::with_capacity(2048);
    shared::push_header(&mut out);
    // writeVersions (lib/flex/build forced by Swc.save).
    let minimum = catalog
        .versions
        .minimum_version
        .as_deref()
        .unwrap_or("null");
    shared::push_versions(&mut out, minimum);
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
    shared::push_features(&mut out, feature_flags);
    render_components(&mut out, catalog);
    if !catalog.libraries.is_empty() {
        out.push_str("  <libraries>\n");
        let paths: Vec<&str> = catalog.libraries.iter().map(|l| l.path.as_str()).collect();
        for pos in hashset_order(&paths) {
            render_library(&mut out, &catalog.libraries[pos])?;
        }
        out.push_str("  </libraries>\n");
    }
    if archive_file_count > 0 {
        out.push_str("  <files>\n");
        for (name, mod_millis) in files {
            if name == crate::archive::CATALOG_XML || name == crate::archive::LIBRARY_SWF {
                continue;
            }
            shared::file_line(&mut out, name, *mod_millis);
        }
        out.push_str("  </files>\n");
    }
    out.push_str("</swc>\n");
    Ok(out)
}

fn render_components(out: &mut String, catalog: &OrderedCatalog) {
    if catalog.components.is_empty() {
        return;
    }
    out.push_str("  <components>\n");
    let names: Vec<&str> = catalog
        .components
        .iter()
        .map(|c| c.class_name.as_str())
        .collect();
    for pos in hashset_order(&names) {
        let c = &catalog.components[pos];
        out.push_str("    <component ");
        shared::attr(out, "className", &c.class_name);
        if let Some(v) = &c.name {
            shared::attr(out, "name", v);
        }
        if let Some(v) = &c.uri {
            shared::attr(out, "uri", v);
        }
        if let Some(v) = &c.icon {
            shared::attr(out, "icon", v);
        }
        if let Some(v) = &c.docs {
            shared::attr(out, "docs", v);
        }
        if let Some(v) = &c.preview {
            shared::attr(out, "preview", v);
        }
        out.push_str(" />\n");
    }
    out.push_str("  </components>\n");
}

fn render_library(out: &mut String, lib: &OrderedLibrary) -> Result<(), String> {
    use std::collections::HashSet;
    shared::library_open(out, &lib.path);
    let mut script_names: HashSet<&str> = HashSet::new();
    for script in &lib.scripts {
        if !script_names.insert(script.name.as_str()) {
            return Err(script.name.clone());
        }
        shared::script_open(out, &script.name, script.modtime, script.signature_checksum);
        // TreeSet<String> definitions: sorted, deduplicated.
        let mut defs: Vec<&str> = script.defs.iter().map(String::as_str).collect();
        defs.sort_by(|a, b| java_string_cmp(a, b));
        defs.dedup();
        for def in defs {
            shared::def_line(out, def);
        }
        render_deps(out, script);
        out.push_str("      </script>\n");
    }
    render_metadata(out, lib);
    render_digests(out, lib);
    out.push_str("    </library>\n");
    Ok(())
}

fn render_deps(out: &mut String, script: &OrderedScript) {
    // Type groups in the depTypeMap HashMap order (first-seen
    // sequence, null type included); deps per type in HashSet order.
    let mut type_order: Vec<Option<&str>> = Vec::new();
    for (ty, _) in &script.deps {
        if !type_order.contains(&ty.as_deref()) {
            type_order.push(ty.as_deref());
        }
    }
    for tpos in hashmap_order(&type_order) {
        let ty = type_order[tpos];
        let ids: Vec<&str> = script
            .deps
            .iter()
            .filter(|(t, _)| t.as_deref() == ty)
            .map(|(_, id)| id.as_str())
            .collect();
        for dpos in hashset_order(&ids) {
            shared::dep_line(out, ids[dpos], ty.unwrap_or("null"));
        }
    }
}

fn render_metadata(out: &mut String, lib: &OrderedLibrary) {
    if lib.metadata_insertions.is_empty() {
        return;
    }
    let refs: Vec<&str> = lib.metadata_insertions.iter().map(String::as_str).collect();
    let order = hashset_order(&refs);
    if order.is_empty() {
        return;
    }
    out.push_str("      <keep-as3-metadata>\n");
    for pos in order {
        shared::metadata_line(out, &lib.metadata_insertions[pos]);
    }
    out.push_str("      </keep-as3-metadata>\n");
}

fn render_digests(out: &mut String, lib: &OrderedLibrary) {
    let ordered = digests_in_map_order(&lib.digests);
    if ordered.is_empty() {
        return;
    }
    out.push_str("      <digests>\n");
    for d in &ordered {
        shared::digest_line(
            out,
            &d.digest_type,
            if d.signed { "true" } else { "false" },
            &d.value,
        );
    }
    out.push_str("      </digests>\n");
}
