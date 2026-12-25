//! Configuration layering for `compc`: the default `${flexlib}/flex-config.xml`
//! (or explicit `-load-config` files) resolved through `flex-config`, plus
//! the reference `Loading configuration file …` lines.
//!
//! compc has no project-filespec layer (`Mxmlc.processConfiguration`'s
//! `<target>-config.xml` pass), so only the default and `-load-config`
//! layers apply.

use ash_config::{FlexConfig, TokenContext};
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

use crate::compc::args::CompcInvocation;
use crate::mxmlc::cli::driver_typed::{DiagnosticCollector, collect_block};

/// Resolved settings the pipeline reads.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "debug/omit-trace/optimize/strict are independent compiler-configuration toggles, not a state machine"
)]
pub struct Config {
    pub flexlib: String,
    pub target_player: String,
    pub locales: Vec<String>,
    pub library_path: Vec<String>,
    /// `-compiler.keep-as3-metadata` (union of config/CLI layers).
    pub keep_as3_metadata: Vec<String>,
    /// `-compiler.debug` as the reference resolves it for compc: the
    /// tool default is on (`DefaultsConfigurator.loadCompcDefaults:81`
    /// sets `compiler.debug=true` below the file/CLI layers), unlike
    /// mxmlc's `false`.
    pub debug: bool,
    /// `-compiler.omit-trace-statements` (reference default on).
    pub omit_trace_statements: bool,
    /// `-compiler.optimize` (effective default on,
    /// `frameworks/flex-config.xml:117`); gates the go-to-definition
    /// `file=` item via `!optimize` (`As3Compiler.java:678-679`).
    pub optimize: bool,
    /// `-compiler.strict` (reference default on).
    pub strict: bool,
    /// `-compiler.allow-source-path-overlap` (Java field default false).
    pub allow_source_path_overlap: bool,
    /// Top-level `<benchmark>` resolved (file < CLI tolerant parse;
    /// Java field default false, `Configuration.java:368`).
    pub benchmark: bool,
    /// Top-level `<benchmark-compiler-details>` resolved raw int
    /// (Java field default 0, `:393`); level mapping in core.
    pub benchmark_compiler_details: i64,
    /// Raw config layer texts (uncovered sections are scanned by the
    /// pipeline exactly like `mxmlc`'s staging does).
    pub texts: Vec<String>,
}

/// Resolve the token context: `+flexlib` > `$FLEX_HOME/frameworks` > `.`.
#[must_use]
pub fn token_context(args: &CompcInvocation) -> TokenContext {
    let home = std::env::var("FLEX_HOME").ok();
    let flexlib = ash_config::compat::resolve_flexlib(args.flexlib.as_deref(), home.as_deref());
    let configname = args
        .configname
        .clone()
        .unwrap_or_else(ash_config::compat::default_configname);
    TokenContext::new(flexlib, configname)
}

/// Tolerant `-benchmark` CLI reading (covered-set string shape):
/// bare/`true`/`1` on, `false`/`0` off, anything else absent (the
/// file layer then wins; Java would reject unparseable at commit).
fn benchmark_cli_override(raw: Option<&str>) -> Option<bool> {
    match raw? {
        v if matches!(v.trim().to_ascii_lowercase().as_str(), "" | "true" | "1") => Some(true),
        v if matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "0") => Some(false),
        _ => None,
    }
}

fn absolutize(path: &str) -> String {
    let path_ref = std::path::Path::new(path);
    if path_ref.is_absolute() {
        return path.to_string();
    }
    std::env::current_dir().map_or_else(
        |_| path.to_string(),
        |cwd| cwd.join(path).to_string_lossy().into_owned(),
    )
}

/// Load the config layers, print the `Loading …` lines, and resolve the
/// covered subset. A missing *default* config only warns (hermetic runs);
/// an unreadable explicit layer is an error.
pub fn resolve(
    args: &CompcInvocation,
    tokens: &TokenContext,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<Config, String> {
    resolve_recorded(args, tokens, stdout, stderr, None)
}

#[expect(
    clippy::too_many_lines,
    reason = "config layering, path checks and reference diagnostic emission form one sequential commit path"
)]
pub(crate) fn resolve_recorded(
    args: &CompcInvocation,
    tokens: &TokenContext,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<Config, String> {
    let mut paths: Vec<(String, bool)> = Vec::new();
    if args.load_config.is_empty() {
        paths.push((tokens.default_config_path(), false));
    } else {
        paths.extend(args.load_config.iter().map(|p| (p.clone(), true)));
    }
    let mut texts: Vec<String> = Vec::new();
    let mut loaded: Vec<String> = Vec::new();
    for (path, explicit) in &paths {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                loaded.push(path.clone());
                texts.push(text);
            }
            Err(e) if !explicit && e.kind() == std::io::ErrorKind::NotFound => {
                let block = DiagnosticBlock::lower_warning(format!(
                    "default config '{path}' not found; using baked-in defaults"
                ))
                .with_code(ReportedCode::Config);
                let _ = write!(stderr, "{}", block.render());
                collect_block(records, &block);
            }
            Err(e) => {
                let block =
                    DiagnosticBlock::file_error("command line", format!("unable to open '{path}'"))
                        .with_code(ReportedCode::Config);
                let _ = write!(stderr, "{}", block.render());
                collect_block(records, &block);
                return Err(e.to_string());
            }
        }
    }
    for path in &loaded {
        let _ = writeln!(stdout, "Loading configuration file {}", absolutize(path));
    }
    let overrides = ash_config::CliOverrides {
        debug: args.debug,
        omit_trace_statements: args.omit_trace_statements,
        allow_source_path_overlap: args.allow_source_path_overlap,
        benchmark: benchmark_cli_override(args.benchmark.as_deref()),
        benchmark_compiler_details: args
            .benchmark_compiler_details
            .as_deref()
            .and_then(|v| v.trim().parse::<i64>().ok()),
        target_player: args.target_player.clone(),
        locale: args.locale_occurrences(),
        library_path: (!args.library_path.is_empty()).then(|| args.library_path.clone()),
        keep_as3_metadata: (!args.keep_as3_metadata.is_empty())
            .then(|| args.keep_as3_metadata.clone()),
        ..ash_config::CliOverrides::default()
    };
    let refs: Vec<(&str, &TokenContext)> = texts.iter().map(|t| (t.as_str(), tokens)).collect();
    let config = match FlexConfig::resolve(&refs, &overrides) {
        Ok(config) => config,
        Err(e) => {
            let block =
                DiagnosticBlock::lower_error(format!("{e}")).with_code(ReportedCode::Config);
            let _ = write!(stderr, "{}", block.render());
            collect_block(records, &block);
            return Err(e.to_string());
        }
    };
    // compc's baked-in default for `compiler.debug` is on
    // (`DefaultsConfigurator.loadCompcDefaults:78-85`); the shared
    // resolver bakes the mxmlc default (`false`, `Source::Defaults`),
    // so an unset layer resolves to true here.
    let debug = match config.compiler.debug.source {
        ash_config::Source::Defaults => true,
        _ => config.compiler.debug.value,
    };
    // Java `CompilerConfiguration.cfgSourcePath` validates every
    // source-path element (`checkNewSourcePathElements`): a missing
    // path is `CannotOpen`, an existing non-directory `NotDirectory`.
    let locales_now = &config.compiler.locale.value;
    for entry in &args.source_path {
        let candidates: Vec<String> = if entry.contains("{locale}") {
            locales_now
                .iter()
                .map(|locale| entry.replace("{locale}", locale))
                .collect()
        } else {
            vec![entry.clone()]
        };
        for path in candidates {
            let p = std::path::Path::new(&path);
            if !p.exists() {
                let block =
                    DiagnosticBlock::file_error("command line", format!("unable to open '{path}'"))
                        .with_code(ReportedCode::Config);
                let _ = write!(stderr, "{}", block.render());
                collect_block(records, &block);
                return Err(format!("unable to open '{path}'"));
            }
            if !p.is_dir() {
                let block = DiagnosticBlock::file_error(
                    "command line",
                    format!("'{path}' is not a directory"),
                )
                .with_code(ReportedCode::Config);
                let _ = write!(stderr, "{}", block.render());
                collect_block(records, &block);
                return Err(format!("'{path}' is not a directory"));
            }
        }
    }
    Ok(Config {
        flexlib: tokens.flexlib.clone(),
        target_player: config.target_player.value,
        locales: config.compiler.locale.value,
        library_path: config.compiler.library_path.value,
        keep_as3_metadata: config.compiler.keep_as3_metadata.value,
        debug,
        omit_trace_statements: config.compiler.omit_trace_statements.value,
        optimize: config.compiler.optimize.value,
        strict: config.compiler.strict.value,
        allow_source_path_overlap: config.compiler.allow_source_path_overlap.value,
        benchmark: config.benchmark.value,
        benchmark_compiler_details: config.benchmark_compiler_details.value,
        texts,
    })
}
