//! Import-resolution provability gate: which package families a
//! catalog can prove absent, and seed-import diagnostic naming.

/// Top-level package families (`flash`, `mx`, `spark`, …) the catalog
/// proves resolvable: at least one definition under the family whose
/// source is a real (on-disk) `.swc` file. This is the
/// import-resolution provability gate: hermetic provisions mark stub
/// definitions with the literal source `framework.swc` (not a file),
/// and partial real catalogs (a lone custom library SWC, no
/// playerglobal/framework globals) cannot prove a missing framework
/// or player package absent either. Only a catalog seeded from the
/// actual globals SWCs (production staging) proves absence.
pub(crate) fn provable_families(
    symbols: &flex_resolve::SymbolTable,
) -> std::collections::HashSet<String> {
    let mut families = std::collections::HashSet::new();
    for (qname, source) in symbols.definitions() {
        if source.as_str().to_ascii_lowercase().ends_with(".swc")
            && std::path::Path::new(source.as_str()).is_file()
        {
            let dotted = qname.dotted().to_string();
            let family = dotted.split('.').next().unwrap_or_default().to_string();
            if !family.is_empty() {
                families.insert(family);
            }
        }
    }
    families
}

/// Top-level family of a package/definition path (`flash.data` →
/// `flash`).
pub(crate) fn path_family(path: &str) -> &str {
    path.split('.').next().unwrap_or(path)
}

/// Whether a package sits under an external prefix
/// (`asc-frontend` `EXTERNAL_PREFIXES`: `flash.`, `mx.`, `spark.`,
/// `fl.`, `air.`, `__AS3__.` — the packages resolved from the loaded
/// globals/framework SWCs rather than the source path). Only these
/// are subject to the provability gate: a non-external import
/// (`import a.B;`) resolves against the source path alone, so its
/// absence is always provable.
pub(crate) fn is_external_family(pkg: &str) -> bool {
    matches!(
        path_family(pkg),
        "flash" | "mx" | "spark" | "fl" | "air" | "__AS3__"
    )
}

/// Package/definition name out of an `unresolved import \`…\``
/// resolver message (wildcard `.*` stripped, matching the
/// reference's `Definition {pkg} could not be found.` naming).
pub(crate) fn unresolved_import_package(message: &str) -> Option<String> {
    let start = message.find('`')? + 1;
    let end = message[start..].find('`')? + start;
    Some(
        message[start..end]
            .strip_suffix(".*")
            .unwrap_or(&message[start..end])
            .to_string(),
    )
}
