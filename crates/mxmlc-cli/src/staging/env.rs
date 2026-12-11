/// Resolve the effective flexlib: `--flexlib` > `$FLEX_HOME/frameworks` >
/// `"."` (mirrors `Mxmlc.processConfiguration` + `token_context`).
#[must_use]
pub fn resolve_flexlib_effective(cli_flexlib: Option<&str>) -> String {
    let home = std::env::var("FLEX_HOME").ok();
    flex_config::compat::resolve_flexlib(cli_flexlib, home.as_deref())
}

/// `true` for `+key=value` append-style args (notably `+flexlib`): the value
/// appends instead of replacing, and must not re-expand already-expanded
/// file-pass paths on the second CLI parse.
#[must_use]
pub fn is_append_flag(arg: &str) -> bool {
    flex_config::compat::is_append_arg(arg)
}

/// Default theme path for a flexlib root (`${flexlib}/themes/Spark/spark.css`).
#[must_use]
pub fn default_theme_for_flexlib(flexlib: &str) -> String {
    flex_config::compat::default_theme_for(flexlib)
}

// ---------------------------------------------------------------------------
// .properties resource bundles: thin staging boundary for flex-compiler-core.
// ---------------------------------------------------------------------------
//
// NOTE FOR THE OWNER OF `flex-compiler-core`: the driver `I18n`
// (`CompilerSlot::I18n`) slot is yours. Implement
// [`PropertiesBundleProvider`] with the real `ResourceBundlePath` wiring and
// consume [`stage_properties_bundles`] for the directory side (locale
// `.properties` dirs); `.properties` files are never staged as compilation
// roots here.

/// Directory-side `.properties` bundle provider boundary.
pub trait PropertiesBundleProvider {
    fn bundle_for(&self, namespace: &str, local: &str, locale: &str) -> Option<(String, String)>;
}

/// No-op provider (hermetic runs without locale dirs).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoPropertiesBundles;

impl PropertiesBundleProvider for NoPropertiesBundles {
    fn bundle_for(&self, _n: &str, _l: &str, _locale: &str) -> Option<(String, String)> {
        None
    }
}

/// Parse one `.properties` file (delegates to `flex-config` so the format
/// has a single owner).
#[must_use]
pub fn parse_properties_file(text: &str) -> Vec<(String, String)> {
    flex_config::compat::parse_properties(text)
}

/// Stage locale `.properties` bundle files found under
/// `{flexlib}/locale/{locale}/` (top-level scan, sorted): the directory side
/// of `ResourceBundlePath`. Missing locale dirs are skipped (hermetic runs).
/// These paths are informational for the `I18n` driver slot — sibling-owned.
#[must_use]
pub fn stage_properties_bundles(flexlib: &str, locales: &[String]) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for locale in locales {
        let dir = std::path::Path::new(flexlib).join("locale").join(locale);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut names: Vec<std::path::PathBuf> =
            entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        names.sort();
        for path in names {
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("properties"))
                && !out.contains(&path)
            {
                out.push(path);
            }
        }
    }
    out
}
