//! Locale resource SWCs (`locale/<loc>/*.swc`) and their `.properties`
//! bundle sources, staged for the locales in use.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One-level locale dir load: every `.swc` on the library path loads.
/// Java builds one `SwcGroup` from the whole `library-path` array
/// (`CompilerSwcContext.java:89-94`); the owning SWC's name never enters
/// that decision.
pub fn load_locale_dir_flat(libpath: &mut flex_compiler_core::SwcLibpath, dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut names: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("swc"))
        })
        .collect();
    names.sort();
    // Bulk load honoring the libpath `jobs` (slice 3a): sorted input
    // order, per-file failures skipped, hits count — identical to
    // the former per-file `load_one` loop for every `jobs` value.
    libpath.load_many(&names)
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

/// `.properties` bundle sources of the loaded locale SWCs (`locale/<loc>/*`
/// entries), as inline compile inputs keyed by their archived entry path
/// (`locale/en_US/components.properties`). Java folds every such entry into
/// a resource bundle (`CompilerSwcContext.java:586-609`) and resolves
/// duplicate paths by the catalog `<file mod>` timestamp, keeping the newer
/// entry (`SwcGroup.java:244-248`; strict `>`, so ties keep the first load).
/// Neither rule looks at the owning SWC's file name.
pub fn locale_bundle_sources(
    libpath: &flex_compiler_core::SwcLibpath,
    locales: &[String],
) -> Vec<flex_compiler_core::Source> {
    // key -> (catalog modtime, text)
    let mut by_key: BTreeMap<String, (i64, String)> = BTreeMap::new();
    for location in libpath.locations() {
        let owned_by_locale = Path::new(location)
            .parent()
            .and_then(Path::file_name)
            .and_then(|dir| dir.to_str())
            .is_some_and(|dir| locales.iter().any(|locale| locale == dir));
        if !owned_by_locale {
            continue;
        }
        let Some(cached) = libpath.cache_location(location) else {
            continue;
        };
        // Sorted entry order (FLEX-8): `entries` is a HashMap — its
        // iteration order is per-process random, and the tie rule
        // below (`>=` keeps the first load) would pick different
        // bundle texts on equal `mod` stamps across runs.
        let mut keys: Vec<&String> = cached.archive.entries.keys().collect();
        keys.sort();
        for key in keys {
            let bytes = &cached.archive.entries[key];
            let in_locale = locales
                .iter()
                .any(|locale| key.starts_with(&format!("locale/{locale}/")));
            if !in_locale || !key.ends_with(".properties") {
                continue;
            }
            let modified = cached
                .catalog
                .files
                .get(key)
                .map_or(i64::MIN, |file| file.modtime);
            match by_key.get(key) {
                Some((prev, _)) if *prev >= modified => {}
                _ => {
                    by_key.insert(
                        key.clone(),
                        (modified, String::from_utf8_lossy(bytes).into_owned()),
                    );
                }
            }
        }
    }
    by_key
        .into_iter()
        .map(|(key, (_, text))| {
            flex_compiler_core::Source::inline(key, flex_compiler_core::mime::PROPERTIES, text)
        })
        .collect()
}
