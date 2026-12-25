//! Config layering (`Mxmlc.processConfiguration` order).
//!
//! Java: baked-in defaults < each `-load-config` file (or
//! `${flexlib}/${configname}-config.xml`) < optional `<target>-config.xml` <
//! CLI flags. Missing explicit files are `command line: Error: unable to
//! open` (exit 1 with `StartMessage` + suffix via `run`); directory
//! `-load-config` is `Error: ... (Is a directory)` (sentinel 3, no
//! `StartMessage`, no suffix); file content errors print their own
//! `{path}({line}): Error: ...` line (sentinel path, `StartMessage` only).

use std::path::Path;
use std::process::ExitCode;

use ash_config::{ConfigError, FlexConfig, LocaleOccurrence, TokenContext};
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::driver_typed::{DiagnosticCollector, collect_block};

/// Resolve the token context: `--flexlib` (or `+flexlib`) >
/// `$FLEX_HOME/frameworks` > `"."` (single owner for the order is
/// `ash_config::compat::resolve_flexlib`).
///
/// Java's `mxmlc` launcher passes `+flexlib=$FLEX_HOME/frameworks`, so a raw
/// `FLEX_HOME` fallback must gain the `frameworks` segment; an explicit
/// `--flexlib` already names the frameworks directory itself. Configname
/// defaults to `"flex"` (mirrors the `flexlib`/`configname` peek in
/// `Mxmlc.processConfiguration`).
pub(crate) fn token_context(args: &MxmlcArgs, custom_tokens: &[(String, String)]) -> TokenContext {
    let home = std::env::var("FLEX_HOME").ok();
    let flexlib =
        ash_config::compat::resolve_flexlib(args.tokens.flexlib.as_deref(), home.as_deref());
    // Feed the resolved flexlib to the emitter chain harvest (script-init
    // superclass walks) so chains resolve without FLEX_HOME env; env
    // roots keep precedence inside the harvest.
    ash_resolve::abc_emit::note_flexlib(Path::new(&flexlib));
    let configname = args
        .tokens
        .configname
        .clone()
        .unwrap_or_else(ash_config::compat::default_configname);
    TokenContext::new(flexlib, configname).with_custom_tokens(custom_tokens.to_vec())
}

/// Load one config file; missing *explicit* `--load-config` files are an
/// error (`ConfigurationIOError`), while a missing *default* config path is
/// a stderr warning with defaults kept (deviation: lets the
/// tool run without an SDK checkout).
pub(crate) fn read_config_file(
    path: &str,
    explicit: bool,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<Option<String>, ConfigError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !explicit => {
            let block = DiagnosticBlock::lower_warning(format!(
                "default config '{path}' not found; using baked-in defaults"
            ))
            .with_code(ReportedCode::Config);
            let _ = write!(stderr, "{}", block.render());
            collect_block(records, &block);
            Ok(None)
        }
        Err(e) => Err(ConfigError::Io(format!("cannot read '{path}': {e}"))),
    }
}

/// Layer the config files and resolve the covered subset: explicit
/// `--load-config` entries, else the default
/// `${flexlib}/${configname}-config.xml`; then `<target>-config.xml`
/// next to the file-spec when present (project-file pass in
/// `Mxmlc.processConfiguration`). Returns the resolved config, the raw
/// layer texts (for the uncovered sections the CLI reads itself) and every
/// loaded path in order (for the reference `Loading ...` lines).
pub(crate) fn resolve_config(
    parsed: &MxmlcArgs,
    tokens: &TokenContext,
    target: &str,
    scanned_locale: Option<&[LocaleOccurrence]>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<(FlexConfig, Vec<String>, Vec<String>), ExitCode> {
    let mut layers: Vec<(String, bool)> = Vec::new();
    if parsed.invocation.load_config.is_empty() || parsed.load_config_append() {
        layers.push((tokens.default_config_path(), false));
    }
    layers.extend(
        parsed
            .invocation
            .load_config
            .iter()
            .map(|p| (p.clone(), true)),
    );
    if let Some(dot) = target.rfind('.') {
        let project = format!("{}-config.xml", &target[..dot]);
        if Path::new(&project).is_file() {
            layers.push((project, false));
        }
    }

    let mut file_layers: Vec<(String, &TokenContext)> = Vec::new();
    let mut loaded: Vec<String> = Vec::new();
    for (path, explicit) in &layers {
        // An explicitly chosen flexlib names the frameworks directory
        // itself, so its default config must exist (reference `+flexlib=…`:
        // `defaults: Error: unable to open '…'` exit 1). Without an explicit
        // flexlib the missing default only warns (hermetic runs).
        if !explicit && parsed.tokens.flexlib.is_some() && !Path::new(path).is_file() {
            let err = ash_config::compat::CompatError::cannot_open("defaults", path);
            let block = super::diagnostics::compat_error_block(&err);
            let _ = write!(stderr, "{}", block.render());
            collect_block(records, &block);
            return Err(ExitCode::from(1));
        }
        // A directory as `-load-config` is `Error: <path> (Is a directory)`
        // with no `StartMessage` and no help suffix;
        // sentinel exit 3 tells `run()` to skip both.
        if *explicit && Path::new(path).is_dir() {
            let block =
                DiagnosticBlock::pathless_error(format!("{} (Is a directory)", absolutize(path)))
                    .with_code(ReportedCode::Config);
            let _ = write!(stderr, "{}", block.render());
            collect_block(records, &block);
            return Err(ExitCode::from(3));
        }
        match read_config_file(path, *explicit, stderr, records) {
            Ok(Some(text)) => {
                loaded.push(path.clone());
                // Strict `FileConfigurator` parity: unknown elements, wrong
                // root, bad values and bad counts fail here with the
                // reference `{path}({line}): Error:` shape (sentinel 4:
                // `StartMessage` on stdout, no help suffix).
                let config_dir = Path::new(path).parent();
                if let Err(strict) = ash_config::strict::validate_file(&text, config_dir, tokens) {
                    for loaded_path in &loaded {
                        let _ = writeln!(
                            stdout,
                            "Loading configuration file {}",
                            absolutize(loaded_path)
                        );
                    }
                    let shown = absolutize(path);
                    let block = match (strict.line, strict.excerpt.as_deref()) {
                        (Some(line), Some(excerpt)) => DiagnosticBlock::generic_excerpt(
                            &shown,
                            line,
                            false,
                            &strict.body,
                            excerpt,
                        ),
                        _ => DiagnosticBlock::file_error(&shown, &strict.body),
                    }
                    .with_code(ReportedCode::Config);
                    let _ = write!(stderr, "{}", block.render());
                    collect_block(records, &block);
                    return Err(ExitCode::from(4));
                }
                file_layers.push((text, tokens));
            }
            Ok(None) => {}
            Err(e) => {
                // Explicit missing files are `command line: Error: unable to
                // open '...'`; the `run()` wrapper adds
                // `StartMessage` + the help suffix.
                let msg = e.to_string();
                let block = if msg.contains("cannot read") {
                    let shown = path.clone();
                    DiagnosticBlock::file_error("command line", format!("unable to open '{shown}'"))
                } else {
                    DiagnosticBlock::lower_error(format!("{e}"))
                }
                .with_code(ReportedCode::Config);
                let _ = write!(stderr, "{}", block.render());
                collect_block(records, &block);
                return Err(ExitCode::from(1));
            }
        }
    }
    let file_refs: Vec<(&str, &TokenContext)> = file_layers
        .iter()
        .map(|(text, tokens)| (text.as_str(), *tokens))
        .collect();

    let config = match FlexConfig::resolve(&file_refs, &parsed.cli_overrides(scanned_locale)) {
        Ok(config) => config,
        Err(e) => {
            let block =
                DiagnosticBlock::lower_error(format!("{e}")).with_code(ReportedCode::Config);
            let _ = write!(stderr, "{}", block.render());
            collect_block(records, &block);
            return Err(ExitCode::from(1));
        }
    };
    let config_texts: Vec<String> = file_layers.iter().map(|(text, _)| text.clone()).collect();
    Ok((config, config_texts, loaded))
}

/// Display form for config paths: absolute like the reference (`<WORKDIR>/…`
/// after harness masking); the runner passes relative paths, so absolutize
/// for display.
fn absolutize(path: &str) -> String {
    if Path::new(path).is_absolute() {
        return path.to_string();
    }
    if let Ok(cwd) = std::env::current_dir() {
        return cwd.join(path).to_string_lossy().into_owned();
    }
    path.to_string()
}
