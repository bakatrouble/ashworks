//! Locale resource SWCs (`locale/<loc>/*.swc`) and their `.properties`
//! bundle sources, staged for the locales in use.

use std::path::{Path, PathBuf};

/// One-level locale dir load that skips AIR-only bundle SWCs.
pub fn load_locale_dir_flat(libpath: &mut flex_compiler_core::SwcLibpath, dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut names: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    names.sort();
    let mut loaded = 0;
    for path in names {
        let is_swc = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("swc"));
        if is_swc && !is_air_only_swc(&path) && libpath.load_one(&path).is_ok() {
            loaded += 1;
        }
    }
    loaded
}

/// Load locale resource SWCs (`{flexlib}/locale/{locale}/*.swc`) into the
/// libpath (mirrors the `locale/{locale}` library-path entry after Java's
/// `{locale}` expansion). Returns the SWC count loaded. Missing locale dirs
/// are not fatal (hermetic runs).
pub fn load_locale_swcs(
    libpath: &mut flex_compiler_core::SwcLibpath,
    flexlib: &str,
    locales: &[String],
) -> usize {
    let mut loaded = 0;
    for locale in locales {
        let dir = Path::new(flexlib).join("locale").join(locale);
        if dir.is_dir() {
            loaded += load_locale_dir_flat(libpath, &dir);
        }
    }
    loaded
}

/// AIR-only locale bundle SWCs (`airframework_rb`, `tool_air_rb`, …). They
/// repeat the Flex bundle keys and are not part of a plain Flex link, so they
/// stay out of locale loads (heuristic: the AIR runtime bundles carry `air`).
#[must_use]
pub fn is_air_only_swc(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.to_ascii_lowercase().contains("air"))
}

/// `.properties` bundle sources of the loaded locale SWCs (`locale/<loc>/*`
/// entries), as inline compile inputs keyed by their SWC path
/// (`locale/en_US/components.properties`). Each key stages once, from the
/// first non-AIR SWC that carries it.
pub fn locale_bundle_sources(
    libpath: &flex_compiler_core::SwcLibpath,
    locales: &[String],
) -> Vec<flex_compiler_core::Source> {
    let mut by_key: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    for location in libpath.locations() {
        let owned_by_locale = Path::new(location)
            .parent()
            .and_then(Path::file_name)
            .and_then(|dir| dir.to_str())
            .is_some_and(|dir| locales.iter().any(|locale| locale == dir));
        if !owned_by_locale || is_air_only_swc(Path::new(location)) {
            continue;
        }
        let Some(cached) = libpath.cache_location(location) else {
            continue;
        };
        for (key, bytes) in &cached.archive.entries {
            let in_locale = locales
                .iter()
                .any(|locale| key.starts_with(&format!("locale/{locale}/")));
            if in_locale && key.ends_with(".properties") && !by_key.contains_key(key) {
                by_key.insert(key.clone(), String::from_utf8_lossy(bytes).into_owned());
            }
        }
    }
    by_key
        .into_iter()
        .map(|(key, text)| {
            flex_compiler_core::Source::inline(key, flex_compiler_core::mime::PROPERTIES, text)
        })
        .collect()
}
