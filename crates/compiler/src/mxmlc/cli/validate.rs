//! Early CLI/config validation (`CommandLineConfiguration` parity).
//!
//! Java: `Mxmlc.processConfiguration` commit phase — after config files load
//! (`Loading` + `StartMessage` are already on stdout when these run) and
//! before compilation. Failures print `{source}: Error: {body}` + the help
//! suffix with exit 1 (`BadVersion` and the as3/es combo use the sourceless
//! `Error:` shape). Later-phase failures (unreadable RSL SWCs, broken
//! services files) belong to staging, not here: they print no `StartMessage`
//! and no suffix.

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

/// Rendered stderr body (without trailing newline or help suffix).
/// `source` is `command line`, or empty for the sourceless `Error:` shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CliError {
    pub(crate) source: String,
    pub(crate) body: String,
}

impl CliError {
    /// Typed block rendered in the reference line shape (caller adds
    /// the trailing newline).
    pub(crate) fn block(&self) -> DiagnosticBlock {
        let block = if self.source.is_empty() {
            DiagnosticBlock::pathless_line(ReportedSeverity::Error, &self.body)
        } else {
            DiagnosticBlock::file_line(&self.source, ReportedSeverity::Error, &self.body)
        };
        block.with_code(ReportedCode::Config)
    }
}

/// Validate CLI values plus file-sourced versions. Returns the typed
/// error (caller prints `StartMessage` + the block + the help suffix).
pub(crate) fn validate_cli(
    args: &MxmlcArgs,
    config: &ash_config::FlexConfig,
    config_texts: &[String],
) -> Result<(), CliError> {
    if let Some(err) = check_versions(args, config_texts) {
        return Err(err);
    }
    if let Some(err) = check_as3_es(args, config) {
        return Err(err);
    }
    if let Some(err) = check_define(args) {
        return Err(err);
    }
    if let Some(err) = check_namespace(args) {
        return Err(err);
    }
    if let Some(err) =
        super::source_path_check::check_source_path(args, &config.compiler.locale.value)
    {
        return Err(err);
    }
    if let Some(err) = check_services_missing(args) {
        return Err(err);
    }
    if let Some(err) = check_externs_missing(args) {
        return Err(err);
    }
    if let Some(err) = check_tools_locale(args) {
        return Err(err);
    }
    if let Some(err) = check_movie_ranges(args) {
        return Err(err);
    }
    if let Some(err) = check_jobs(args) {
        return Err(err);
    }
    if let Some(err) = check_max_errors(args) {
        return Err(err);
    }
    if let Some(err) = check_rsl_domain(args) {
        return Err(err);
    }
    if let Some(err) = check_optimizer(args) {
        return Err(err);
    }
    Ok(())
}

/// Stage 4 ABC-optimizer selection (`-optimizer.*`): unknown pass
/// names, an empty selection, and the explicit-off/passes conflict
/// are configuration errors — never silently ignored.
fn check_optimizer(args: &MxmlcArgs) -> Option<CliError> {
    match super::optimizer_flags::abc_optimizer_config(args) {
        Ok(_) => None,
        Err(body) => Some(CliError {
            source: "command line".to_string(),
            body,
        }),
    }
}

/// `-rsl-domain=swc,domain,…` (Java alias of
/// `runtime-shared-library-settings.application-domain`): each entry must
/// name a library and one of the four domain keywords. A lone token is
/// treated as a library path and fails to open.
fn check_rsl_domain(args: &MxmlcArgs) -> Option<CliError> {
    const DOMAINS: [&str; 4] = ["current", "default", "parent", "top-level"];
    for value in &args.swc_rsl.rsl_domain {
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

use super::validate_versions::check_versions;

/// `-as3=false -es=false` (effective values after layering): the reference
/// requires at least one object model.
fn check_as3_es(args: &MxmlcArgs, config: &ash_config::FlexConfig) -> Option<CliError> {
    let as3 = args.compiler.as3.unwrap_or(config.compiler.as3.value);
    let es = args.compiler.es.unwrap_or(config.compiler.es.value);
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
fn check_define(args: &MxmlcArgs) -> Option<CliError> {
    for value in &args.compiler.define_values() {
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
fn check_namespace(args: &MxmlcArgs) -> Option<CliError> {
    for value in &args.paths.namespace {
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

/// `-compiler.services` naming a missing file.
fn check_services_missing(args: &MxmlcArgs) -> Option<CliError> {
    for value in &args.paths.compiler_services {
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
fn check_externs_missing(args: &MxmlcArgs) -> Option<CliError> {
    for value in &args.paths.compiler_external_library_path {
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
fn check_tools_locale(args: &MxmlcArgs) -> Option<CliError> {
    let locale = args.dotted.tools_locale.as_deref()?;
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

/// Port-only `-jobs` worker count: an integer in `1..=1024` (or the
/// bare-flag `auto` sentinel); anything else is a config error.
fn check_jobs(args: &MxmlcArgs) -> Option<CliError> {
    let raw = args.compiler.jobs.as_deref()?;
    super::jobs_flag::jobs_error(raw).map(|body| CliError {
        source: "command line".to_string(),
        body,
    })
}

/// Port-only `--max-errors` cap: any non-negative integer (`0` =
/// unlimited); anything else is a config error.
fn check_max_errors(args: &MxmlcArgs) -> Option<CliError> {
    let raw = args.diagnostics_extras.max_errors.as_deref()?;
    if raw.trim().parse::<usize>().is_ok() {
        return None;
    }
    Some(CliError {
        source: "command line".to_string(),
        body: format!("variable max-errors specifies illegal value '{raw}'"),
    })
}

/// CLI movie ranges: frame-rate and script-limits must be positive,
/// default-size must be legal dimensions.
fn check_movie_ranges(args: &MxmlcArgs) -> Option<CliError> {
    if let Some(raw) = &args.defaults.default_frame_rate {
        let ok = raw.trim().parse::<i64>().is_ok_and(|v| v > 0);
        if !ok {
            return Some(CliError {
                source: "command line".to_string(),
                body: "'default-frame-rate' must be greater than zero\"".to_string(),
            });
        }
    }
    if let Some(pair) = &args.defaults.default_script_limits {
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
    if let Some(pair) = &args.defaults.default_size {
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

pub(crate) fn absolutize(path: &str) -> String {
    if std::path::Path::new(path).is_absolute() {
        return path.to_string();
    }
    if let Ok(cwd) = std::env::current_dir() {
        return cwd.join(path).to_string_lossy().into_owned();
    }
    path.to_string()
}
