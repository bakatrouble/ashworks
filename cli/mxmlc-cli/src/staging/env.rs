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
use flex_compiler_core::SourcePath;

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

/// Stage `.properties` files found directly under a `-source-path` entry
/// as compilation roots (the directory half of Java's
/// `ResourceBundlePath`: `CompilerAPI.findResourceBundle` calls
/// `sourcePath.findSource(namespaceURI, localPart)`,
/// `CompilerAPI.java:3306-3310`, for a bundle named by a compilation unit's
/// `resourceBundleHistory`). This is how a workdir bundle such as
/// `locale/en_US/MyBundle.properties` reaches the `I18n` slot when that
/// directory is on `-source-path`; framework locale bundles are staged
/// separately by [`stage_properties_bundles`].
#[must_use]
pub fn stage_source_path_properties(source_path: &SourcePath) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for dir in &source_path.directories {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut paths: Vec<std::path::PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("properties"))
            })
            .collect();
        paths.sort();
        for path in paths {
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Runtime homes for the `{playerglobalHome}` / `{airHome}` config tokens
// (Java `CompilerConfiguration.expandRuntimeTokens:196-237`).
// ---------------------------------------------------------------------------

/// Resolved `PLAYERGLOBAL_HOME` / `AIR_HOME` roots for token expansion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeHomes {
    /// `{playerglobalHome}` replacement.
    pub playerglobal: String,
    /// `{airHome}` replacement (the literal token when unresolved,
    /// exactly like Java leaving it in place for the commit error).
    pub air: String,
}

/// Pure resolution core: `env.properties` property (`env.X`) beats the
/// environment variable `X`. Unresolved player home falls back to
/// `{flexlib}/libs/player` (the port's documented hermetic deviation —
/// Java leaves the token verbatim); unresolved air home stays the
/// literal `{airHome}` token (Java parity: the shipped SDK has no
/// `airglobal.swc` under flexlib until an AIR SDK is merged in).
#[must_use]
pub fn resolve_runtime_homes(
    flexlib: &str,
    file_props: &[(String, String)],
    env: &dyn Fn(&str) -> Option<String>,
) -> RuntimeHomes {
    let from_file = |key: &str| {
        file_props
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    };
    let playerglobal = from_file("env.PLAYERGLOBAL_HOME")
        .or_else(|| env("PLAYERGLOBAL_HOME"))
        .unwrap_or_else(|| format!("{flexlib}/libs/player"));
    let air = from_file("env.AIR_HOME")
        .or_else(|| env("AIR_HOME"))
        .unwrap_or_else(|| "{airHome}".to_string());
    RuntimeHomes { playerglobal, air }
}

/// Resolve the runtime homes for a flexlib: properties from
/// `<flexlib>/../env.properties` (the FLEX_HOME-level file Java reads
/// from its classpath) when present, else environment variables only.
#[must_use]
pub fn runtime_homes(flexlib: &str) -> RuntimeHomes {
    let props_path = std::path::Path::new(flexlib)
        .parent()
        .map(|parent| parent.join("env.properties"));
    let file_props = props_path
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map_or_else(Vec::new, |text| parse_properties_file(&text));
    resolve_runtime_homes(flexlib, &file_props, &|key| std::env::var(key).ok())
}
