//! Early CLI/config validation (`CommandLineConfiguration` parity).
//!
//! Java: `Mxmlc.processConfiguration` commit phase — after config files load
//! (`Loading` + `StartMessage` are already on stdout when these run) and
//! before compilation. Failures print `{source}: Error: {body}` + the help
//! suffix with exit 1 (`BadVersion` and the as3/es combo use the sourceless
//! `Error:` shape). Later-phase failures (unreadable RSL SWCs, broken
//! services files) belong to staging, not here: they print no `StartMessage`
//! and no suffix.

use super::args::Args;
use super::validate_stage::find_tag_values;

/// Rendered stderr body (without trailing newline or help suffix).
/// `source` is `command line`, or empty for the sourceless `Error:` shape.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CliError {
    source: String,
    body: String,
}

impl CliError {
    fn line(&self) -> String {
        if self.source.is_empty() {
            format!("Error: {}", self.body)
        } else {
            format!("{}: Error: {}", self.source, self.body)
        }
    }
}

/// Validate CLI values plus file-sourced versions. Returns the stderr error
/// line (caller prints `StartMessage` + this line + the help suffix).
pub(crate) fn validate_cli(
    args: &Args,
    config: &flex_config::FlexConfig,
    config_texts: &[String],
) -> Result<(), String> {
    if let Some(err) = check_versions(args, config_texts) {
        return Err(err.line());
    }
    if let Some(err) = check_as3_es(args, config) {
        return Err(err.line());
    }
    if let Some(err) = check_define(args) {
        return Err(err.line());
    }
    if let Some(err) = check_namespace(args) {
        return Err(err.line());
    }
    if let Some(err) = check_source_path(args, &config.compiler.locale.value) {
        return Err(err.line());
    }
    if let Some(err) = check_services_missing(args) {
        return Err(err.line());
    }
    if let Some(err) = check_externs_missing(args) {
        return Err(err.line());
    }
    if let Some(err) = check_tools_locale(args) {
        return Err(err.line());
    }
    if let Some(err) = check_movie_ranges(args) {
        return Err(err.line());
    }
    if let Some(err) = check_rsl_domain(args) {
        return Err(err.line());
    }
    Ok(())
}

/// `-rsl-domain=swc,domain,…` (Java alias of
/// `runtime-shared-library-settings.application-domain`): each entry must
/// name a library and one of the four domain keywords. A lone token is
/// treated as a library path and fails to open.
fn check_rsl_domain(args: &Args) -> Option<CliError> {
    const DOMAINS: [&str; 4] = ["current", "default", "parent", "top-level"];
    for value in &args.swc.dotted.rsl_domain {
        let Some((library, domain)) = value.split_once(',') else {
            return Some(CliError {
                source: "command line".to_string(),
                body: format!("unable to open '{value}'"),
            });
        };
        if !DOMAINS.contains(&domain) {
            return Some(CliError {
                source: "command line".to_string(),
                body: format!(
                    "configuration variable runtime-shared-library-settings.application-domain must be one of the following: 'current', 'default', 'parent', or 'top-level', got '{domain}'. The value was specified for library {}.",
                    absolute(library)
                ),
            });
        }
    }
    None
}

/// Display form for library paths: absolute like the reference.
fn absolute(path: &str) -> String {
    let p = std::path::Path::new(path);
    if p.is_absolute() {
        return path.to_string();
    }
    std::env::current_dir().map_or_else(
        |_| path.to_string(),
        |cwd| cwd.join(p).to_string_lossy().into_owned(),
    )
}

/// `-compiler.mxml.compatibility-version`, `-compiler.minimum-supported-`
/// `version`, `-compiler.mxml.minimum-supported-version` (CLI) and
/// `<minimum-supported-version>` (config files): `BadVersion` when the
/// dotted form is unknown or malformed.
fn check_versions(args: &Args, config_texts: &[String]) -> Option<CliError> {
    let bad = |value: &str| CliError {
        source: String::new(),
        body: format!("Invalid version specified, '{value}'"),
    };
    if let Some(v) = &args.swc.compiler_mxml_compatibility_version
        && !is_compat_version(v)
    {
        return Some(bad(v));
    }
    if let Some(v) = &args.swc.dotted.compiler_minimum_supported_version
        && !is_minimum_version(v)
    {
        return Some(bad(v));
    }
    if let Some(v) = &args.swc.dotted.compiler_mxml_minimum_supported_version
        && !is_minimum_version(v)
    {
        return Some(bad(v));
    }
    for text in config_texts {
        for value in find_tag_values(text, "minimum-supported-version") {
            if !is_minimum_version(&value) {
                return Some(bad(&value));
            }
        }
    }
    None
}

/// Dotted `N.N.N` with major in `[earliest, latest]`, minors non-negative.
fn check_version(value: &str, earliest_major: i32, latest_major: i32) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    if parts.is_empty() {
        return false;
    }
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            return false;
        }
        let Ok(num) = part.parse::<i32>() else {
            return false;
        };
        if i == 0 {
            if num < earliest_major || num > latest_major {
                return false;
            }
        } else if num < 0 {
            return false;
        }
    }
    true
}

fn is_compat_version(value: &str) -> bool {
    check_version(value, 3, 4)
}

fn is_minimum_version(value: &str) -> bool {
    check_version(value, 2, 4)
}

/// `-as3=false -es=false` (effective values after layering): the reference
/// requires at least one object model.
fn check_as3_es(args: &Args, config: &flex_config::FlexConfig) -> Option<CliError> {
    let as3 = args.swc.dotted.as3.unwrap_or(config.compiler.as3.value);
    let es = args.swc.dotted.es.unwrap_or(config.compiler.es.value);
    if (as3 && es) || (!as3 && !es) {
        return Some(CliError {
            source: String::new(),
            body: format!(
                "Invalid -as3 and -es combination. -as3={as3} and -es={es}. Either one of them can be 'true'."
            ),
        });
    }
    None
}

/// `-define` / `-compiler.define`: `NAMESPACE::name,value` shape.
fn check_define(args: &Args) -> Option<CliError> {
    for value in args
        .swc
        .dotted
        .define
        .iter()
        .chain(args.swc.dotted.compiler_define.iter())
    {
        let parts: Vec<String> = value
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect();
        if parts.len() != 2 {
            continue;
        }
        if !parts[0].contains("::") {
            return Some(CliError {
                source: "command line".to_string(),
                body: format!(
                    "configuration variable 'compiler.define' must be of the form 'NAMESPACE::name,value', got '{}'",
                    parts.join(" ")
                ),
            });
        }
    }
    None
}

/// `-namespace` / `-compiler.namespaces.namespace`: URI plus manifest.
fn check_namespace(args: &Args) -> Option<CliError> {
    for value in args
        .namespace
        .iter()
        .chain(args.swc.compiler_namespaces_namespace.iter())
    {
        let parts: Vec<&str> = value
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() < 2 {
            return Some(CliError {
                source: "command line".to_string(),
                body: "the 'namespace' configuration variable requires at least one manifest file to be specified".to_string(),
            });
        }
    }
    None
}

/// `-source-path` / `-compiler.source-path` entries, expanded per
/// locale (`CompilerConfiguration.cfgSourcePath` /
/// `expandLocaleToken`, `CompilerConfiguration.java:263-300,1987-2019`):
/// a missing expansion fails `CannotOpen` during token expansion
/// (`unable to open '{expanded}'`, before any directory check), an
/// existing file fails `NotDirectory` afterwards. `{locale}` elements
/// expand to nothing when no locales are configured.
fn check_source_path(args: &Args, locales: &[String]) -> Option<CliError> {
    let mut pieces: Vec<String> = Vec::new();
    for value in args
        .source_path
        .iter()
        .chain(args.swc.compiler_source_path.iter())
    {
        for piece in value.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            if piece.contains("{locale}") {
                for locale in locales {
                    pieces.push(piece.replace("{locale}", locale));
                }
            } else {
                pieces.push(piece.to_string());
            }
        }
    }
    let pieces: Vec<&str> = pieces
        .iter()
        .map(String::as_str)
        .filter(|p| !p.contains('{'))
        .collect();
    for piece in &pieces {
        if !std::path::Path::new(piece).exists() {
            return Some(CliError {
                source: "command line".to_string(),
                body: format!("unable to open '{piece}'"),
            });
        }
    }
    for piece in &pieces {
        if std::path::Path::new(piece).is_file() {
            let shown = absolutize(piece);
            return Some(CliError {
                source: "command line".to_string(),
                body: format!("'{shown}' is not a directory"),
            });
        }
    }
    None
}

/// `-compiler.services` naming a missing file.
fn check_services_missing(args: &Args) -> Option<CliError> {
    for value in &args.swc.compiler_services {
        for piece in value.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            if !std::path::Path::new(piece).exists() {
                return Some(CliError {
                    source: "command line".to_string(),
                    body: format!("unable to open '{piece}'"),
                });
            }
        }
    }
    None
}

/// `-compiler.external-library-path` naming a missing file.
fn check_externs_missing(args: &Args) -> Option<CliError> {
    for value in &args.swc.compiler_external_library_path {
        for piece in value.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            if !std::path::Path::new(piece).exists() {
                return Some(CliError {
                    source: "command line".to_string(),
                    body: format!("unable to open '{piece}'"),
                });
            }
        }
    }
    None
}

/// `-tools-locale` naming an unavailable locale.
fn check_tools_locale(args: &Args) -> Option<CliError> {
    let locale = args.swc.dotted.tools_locale.as_deref()?;
    if tools_locale_available(locale) {
        return None;
    }
    Some(CliError {
        source: "command line".to_string(),
        body: "the tools locale, 'tools-locale', is not available.".to_string(),
    })
}

/// Locales with a compiled tools bundle (mirrors the
/// `flex-localization` rollout; `en`/`en_US` is the default bundle).
fn tools_locale_available(locale: &str) -> bool {
    const SUPPORTED: &[&str] = &[
        "da", "de", "es", "fi", "fr", "it", "ja", "ko", "nb", "nl", "pt", "ru", "sv", "zh_CN",
        "zh_TW",
    ];
    let normalized = locale.replace('-', "_");
    if normalized == "en" || normalized == "en_US" {
        return true;
    }
    if SUPPORTED.contains(&normalized.as_str()) {
        return true;
    }
    if let Some((language, _)) = normalized.split_once('_')
        && SUPPORTED.contains(&language)
    {
        return true;
    }
    false
}

/// CLI movie ranges: frame-rate and script-limits must be positive,
/// default-size must be legal dimensions.
fn check_movie_ranges(args: &Args) -> Option<CliError> {
    if let Some(raw) = &args.default_frame_rate {
        let ok = raw.trim().parse::<i64>().is_ok_and(|v| v > 0);
        if !ok {
            return Some(CliError {
                source: "command line".to_string(),
                body: "'default-frame-rate' must be greater than zero\"".to_string(),
            });
        }
    }
    if let Some(pair) = &args.default_script_limits {
        let pieces = split_values(pair);
        let ok = pieces.len() == 2
            && pieces.iter().all(|p| {
                p.parse::<i64>().is_ok_and(|v| v > 0)
                    && u16::try_from(p.parse::<i64>().unwrap_or(-1)).is_ok()
            });
        if !ok {
            return Some(CliError {
                source: "command line".to_string(),
                body: "'default-script-limits' must be greater than zero\"".to_string(),
            });
        }
    }
    if let Some(pair) = &args.default_size {
        let pieces = split_values(pair);
        let ok = pieces.len() == 2
            && pieces
                .iter()
                .all(|p| p.parse::<u32>().is_ok_and(|v| (1..=4096).contains(&v)));
        if !ok {
            let shown = pieces.join(",");
            return Some(CliError {
                source: "command line".to_string(),
                body: format!("variable default-size specifies illegal dimensions '{shown}'"),
            });
        }
    }
    None
}

fn split_values(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        for piece in value.split([',', ' ', '\t', '\n']) {
            let piece = piece.trim();
            if !piece.is_empty() {
                out.push(piece.to_string());
            }
        }
    }
    out
}

fn absolutize(path: &str) -> String {
    if std::path::Path::new(path).is_absolute() {
        return path.to_string();
    }
    if let Ok(cwd) = std::env::current_dir() {
        return cwd.join(path).to_string_lossy().into_owned();
    }
    path.to_string()
}
