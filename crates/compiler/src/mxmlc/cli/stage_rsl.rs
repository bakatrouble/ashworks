//! Digest-less RSL reference probe split from `stage.rs` (layout cap).

/// Whether the target text references any class defined by a digest-less
/// RSL SWC (slash, dotted, colon, or short form): the reference verifies
/// digests for RSLs it actually links, so only a referenced SWC keeps the
/// fatal digest error on loaderless targets.
use crate::mxmlc::staging::paths::resolve_entry;
pub(crate) fn rsl_referenced(swc_arg: &str, flexlib: &str, text: &str) -> bool {
    let resolved = resolve_entry(swc_arg, flexlib);
    let path = std::path::Path::new(&resolved);
    if !path.is_file() {
        return false;
    }
    let mut cache = ash_swc::SwcCache::new();
    let locations = cache.load_path(path).unwrap_or_default();
    let Some(catalog) = locations
        .first()
        .and_then(|loc| cache.get(loc))
        .map(|cached| &cached.catalog)
    else {
        return false;
    };
    let Some(library) = catalog.libraries.get(ash_swc::archive::LIBRARY_SWF) else {
        return false;
    };
    let mut names: Vec<String> = Vec::new();
    for script in &library.scripts {
        names.push(script.name.replace('/', "."));
        if let Some(short) = script.name.rsplit('/').next() {
            names.push(short.to_string());
        }
        for def in &script.defs {
            names.push(def.replace(':', "."));
            if let Some(short) = def.rsplit(':').next() {
                names.push(short.to_string());
            }
        }
    }
    names
        .iter()
        .any(|name| !name.is_empty() && text.contains(name))
}
