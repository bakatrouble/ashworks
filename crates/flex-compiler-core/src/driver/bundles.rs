//! `CompilerAPI.checkResourceBundles` resolution pass.

use std::collections::HashMap;

use crate::CompilationUnit;

/// `CompilerAPI.checkResourceBundles` (`CompilerAPI.java:4370-4393`,
/// called from `compile` at `:1664`): resolve every unit's
/// `resourceBundleHistory` against the compiled bundle units and
/// record their top-level definitions in `resource_bundles`
/// (`CULinkable.java:47` unions them into the script's deps). A
/// bundle unit provides the bundle named by its `.properties`
/// file stem (the `I18n` slot's registration key); later
/// registrations overwrite earlier ones, mirroring
/// `SymbolTable.registerResourceBundle`'s `put`
/// (`SymbolTable.java:386-395`). A unit never resolves a bundle
/// to itself: the generated bundle class carries no self edge.
pub(super) fn check_resource_bundles(units: &mut [CompilationUnit]) {
    let mut providers: HashMap<String, (String, Vec<String>)> = HashMap::new();
    for unit in units.iter() {
        if let Some(stem) = properties_stem(&unit.source_name) {
            providers.insert(stem, (unit.source_name.clone(), unit.definitions.clone()));
        }
    }
    for unit in units.iter_mut() {
        if unit.resource_bundle_history.is_empty() {
            continue;
        }
        let mut resolved: Vec<String> = Vec::new();
        for name in &unit.resource_bundle_history {
            // `resolveResourceBundleName` matches on the bundle
            // QName's local part (`CompilerAPI.java:3978-3984`).
            let local = name.rsplit([':', '.']).next().unwrap_or(name.as_str());
            if let Some((source, defs)) = providers.get(local)
                && source != &unit.source_name
            {
                for def in defs {
                    if !resolved.contains(def) {
                        resolved.push(def.clone());
                    }
                }
            }
        }
        unit.resource_bundles = resolved;
    }
}

/// Bundle short name of a `.properties` source path (file stem), or
/// `None` for any other source.
fn properties_stem(source_name: &str) -> Option<String> {
    let base = source_name.rsplit(['/', '\\']).next()?;
    let stem = base.strip_suffix(".properties").or_else(|| {
        let suffix_at = base.len().checked_sub(".properties".len())?;
        base[suffix_at..]
            .eq_ignore_ascii_case(".properties")
            .then_some(&base[..suffix_at])
    })?;
    (!stem.is_empty()).then(|| stem.to_string())
}
