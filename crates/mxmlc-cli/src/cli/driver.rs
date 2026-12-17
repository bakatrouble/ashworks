//! CLI driver: parse args, early exits, config load, target pick,
//! dump-config side effect, then compile. Split from [`super`] (layout cap).

use std::process::ExitCode;

use clap::Parser as _;

use super::compile::{CompileRequest, compile_target};
use super::config_args::mxmlc_args::MxmlcArgs;
use super::early_exit::early_exit;
use super::layer::{resolve_config, token_context};
use super::{extract_dup_var, extract_unknown_var, is_interspersed};
use flex_config::normalize::normalize_java_flags;
use flex_config::{FlexConfig, TokenContext};

/// Parse CLI args; on clap failure emit the reference `StartMessage` +
/// config-variable error and return the exit code.
fn parse_cli_args(
    args: Vec<String>,
    append: bool,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<MxmlcArgs, ExitCode> {
    // `AmbiguousParse`: `-compiler.locale en_US Hello.as` cannot be split
    // between the list option and the default file specs.
    if let Some(var) = flex_config::normalize::ambiguous_list_var(&args) {
        let _ = write!(stdout, "{}", super::help::start_message());
        let _ = write!(
            stderr,
            "command line: Error: ambiguous argument list; unable to determine where '{var}' parameters end, and default 'file-specs' parameters begin.  Use '--' to terminate the parameter list, or perhaps use the '-{var}=val[,val]+' syntax instead.\n{}",
            super::help::HELP_SUFFIX
        );
        return Err(ExitCode::from(1));
    }
    match MxmlcArgs::try_parse_from(std::iter::once("mxmlc-cli".to_string()).chain(args)) {
        Ok(mut parsed) => {
            parsed.invocation.load_config_append = append;
            // `-define` arity is a CLI-parse error in the reference
            // (`IncorrectArgumentCount`, no `Loading` line): values that do
            // not split into exactly 2 comma parts fail before any config
            // file loads. Shape errors (`BadDefinition`) surface later at
            // commit time instead.
            for value in parsed.compiler.define_values() {
                let got = value
                    .split(',')
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .count();
                if got != 2 {
                    let _ = write!(stdout, "{}", super::help::start_message());
                    let _ = write!(
                        stderr,
                        "command line: Error: configuration variable 'compiler.define' expected 2 argument(s), got {got}\n{}",
                        super::help::HELP_SUFFIX
                    );
                    return Err(ExitCode::from(1));
                }
            }
            Ok(parsed)
        }
        Err(e) => {
            let msg = e.render().to_string();
            // Duplicate single-set variables: clap reports
            // `cannot be used multiple times`; reference reports
            // `must only be set once` with `StartMessage`, exit 1.
            if msg.contains("cannot be used multiple times")
                && let Some(var) = extract_dup_var(&msg)
            {
                let _ = write!(stdout, "{}", super::help::start_message());
                let _ = write!(
                    stderr,
                    "command line: Error: configuration variable '{var}' must only be set once\n{}",
                    super::help::HELP_SUFFIX
                );
                return Err(ExitCode::from(1));
            }
            let var = extract_unknown_var(&msg).unwrap_or_else(|| "?".to_string());
            let _ = write!(stdout, "{}", super::help::start_message());
            let _ = write!(
                stderr,
                "command line: Error: unknown configuration variable '{var}'\n{}",
                super::help::HELP_SUFFIX
            );
            Err(ExitCode::from(1))
        }
    }
}

/// Resolved driver config plus the validated target list (one entry
/// in legacy single-target mode, N in multi-target mode).
type LoadedDriverConfig = (
    FlexConfig,
    Vec<String>,
    Vec<String>,
    Vec<super::multi_target::TargetSpec>,
);

/// Config-commit path checks (`expandTokens`): declared
/// external/library entries, then `{locale}` expansions. `true` when
/// the compile must stop (the report already printed the block).
#[allow(
    clippy::too_many_arguments,
    reason = "one-pass commit check over the resolved driver inputs"
)]
fn report_commit_path_errors(
    parsed: &MxmlcArgs,
    config: &flex_config::FlexConfig,
    config_texts: &[String],
    loaded: &[String],
    tokens: &TokenContext,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> bool {
    super::locale_paths::report_config_path_error(
        config,
        config_texts,
        loaded,
        &tokens.flexlib,
        crate::staging::swc_side::player_version(parsed, config),
        stdout,
        stderr,
    ) || super::locale_paths::report_locale_error(
        config,
        config_texts,
        loaded,
        &tokens.flexlib,
        stdout,
        stderr,
    )
}

/// Load the layered config, print the reference `Loading ...` lines, and
/// resolve the target list: multi-target specs when `--target` was
/// given, else exactly one file-spec (`Mxmlc`: OnlyOneSource /
/// MustSpecifyTarget). Returns the config, its raw texts, and the
/// targets (a lone target in legacy single-target mode).
fn load_driver_config(
    parsed: &MxmlcArgs,
    tokens: &TokenContext,
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<LoadedDriverConfig, ExitCode> {
    // File-spec check needs the target; but the reference loads the default
    // config first (Loading line) even when the spec is missing.
    // Interspersed defaults fail during command-line parse, before
    // any config file loads: no `Loading` line, `StartMessage` only.
    if parsed.file_specs.len() > 1 && is_interspersed(raw, &parsed.file_specs) {
        let _ = write!(stdout, "{}", super::help::start_message());
        let _ = write!(
            stderr,
            "command line: Error: default arguments may not be interspersed with other options\n{}",
            super::help::HELP_SUFFIX
        );
        return Err(ExitCode::from(1));
    }
    // Resolve with a dummy target to get the Loading line, then validate.
    // Locale occurrences are scanned from the raw argv here (the
    // `+=` flags and spelling interleave the normalized parse loses).
    let scanned_locale = flex_config::normalize::scan_locale_occurrences(raw);
    let dummy = parsed.file_specs.first().map_or("", String::as_str);
    let (config, config_texts, loaded) =
        match resolve_config(parsed, tokens, dummy, Some(&scanned_locale), stdout, stderr) {
            Ok(resolved) => resolved,
            Err(code) => {
                // Sentinel 3 (directory `-load-config`): reference prints only
                // `Error: ... (Is a directory)`, no `StartMessage`, no suffix.
                if code == ExitCode::from(3) {
                    return Err(ExitCode::from(1));
                }
                // Sentinel 4 (strict config content error): `Loading` lines and
                // the `{path}({line}): Error:` body are already printed by
                // `resolve_config`; only `StartMessage` still belongs on stdout
                // (reference prints no help suffix for file content errors).
                if code == ExitCode::from(4) {
                    let _ = write!(stdout, "{}", super::help::start_message());
                    return Err(ExitCode::from(1));
                }
                let _ = write!(stdout, "{}", super::help::start_message());
                let _ = write!(stderr, "{}", super::help::HELP_SUFFIX);
                return Err(code);
            }
        };
    for path in &loaded {
        // Reference prints config paths absolute (`<WORKDIR>/mini.xml`);
        // the runner passes relative `mini.xml`, so absolutize for display.
        let shown = if std::path::Path::new(path).is_absolute() {
            path.clone()
        } else if let Ok(cwd) = std::env::current_dir() {
            cwd.join(path).to_string_lossy().into_owned()
        } else {
            path.clone()
        };
        let _ = writeln!(stdout, "Loading configuration file {shown}");
    }
    // Targetless resource-module compile (after `Loading`, no banner).
    // Multi-target specs are targets, so the targetless path is off.
    if let Some(result) = super::resource_module::resource_module_target(
        parsed.file_specs.is_empty() && parsed.output_extras.target.is_empty(),
        &parsed.swc_rsl.include_resource_bundles,
        &parsed.paths.source_path,
        &config.compiler.locale.value,
        stderr,
    ) {
        return result.map(|generated| {
            (
                config,
                config_texts,
                loaded.clone(),
                vec![super::multi_target::TargetSpec::application(generated)],
            )
        });
    }
    // Config-declared external/library entries must open at config
    // commit (Java `expandTokens`), before the missing-target check
    // below; `{locale}` expansions ride the same pass.
    if report_commit_path_errors(
        parsed,
        &config,
        &config_texts,
        &loaded,
        tokens,
        stdout,
        stderr,
    ) {
        return Err(ExitCode::from(1));
    }
    // Multi-target mode: validate the `--target` specs against the
    // shared CLI surface (mixing, malformed values, output conflicts).
    // The config above resolved with no sibling `<target>-config.xml`
    // layer: one invocation, one shared config (see `multi_target`).
    if !parsed.output_extras.target.is_empty() {
        let specs = super::multi_target::validate_target_specs(parsed, stdout, stderr)?;
        return Ok((config, config_texts, loaded, specs));
    }
    // Exactly one file-spec (`Mxmlc`: OnlyOneSource / MustSpecifyTarget).
    let target: super::multi_target::TargetSpec = match parsed.file_specs.as_slice() {
        [one] => super::multi_target::TargetSpec::application(one.clone()),
        [] => {
            let _ = write!(stdout, "{}", super::help::start_message());
            let _ = write!(
                stderr,
                "Error: a target file must be specified\n{}",
                super::help::HELP_SUFFIX
            );
            return Err(ExitCode::from(1));
        }
        _ => {
            // Interspersed defaults: a flag between two file specs
            // is `default arguments may not be interspersed`, not
            // `OnlyOneSource` (reference `CommandLineConfiguration`).
            if is_interspersed(raw, &parsed.file_specs) {
                let _ = write!(stdout, "{}", super::help::start_message());
                let _ = write!(
                    stderr,
                    "command line: Error: default arguments may not be interspersed with other options\n{}",
                    super::help::HELP_SUFFIX
                );
                return Err(ExitCode::from(1));
            }
            let _ = write!(stdout, "{}", super::help::start_message());
            let _ = write!(
                stderr,
                "Error: only one source is allowed in the filespec\n{}",
                super::help::HELP_SUFFIX
            );
            return Err(ExitCode::from(1));
        }
    };
    Ok((config, config_texts, loaded, vec![target]))
}

/// Inner driver (pre-scan done): `check_raw_append` gates the `+=` probe so
/// the recursive `+token` path skips it (it already filtered).
pub(crate) fn run_inner(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    check_raw_append: bool,
    custom_tokens: &[(String, String)],
) -> ExitCode {
    let append = check_raw_append && raw.iter().any(|a| a.contains("load-config+="));
    let args = normalize_java_flags(raw);
    let parsed = match parse_cli_args(args, append, stdout, stderr) {
        Ok(parsed) => parsed,
        Err(code) => return code,
    };
    if let Some(code) = early_exit(&parsed, raw, stdout) {
        return code;
    }
    let tokens = token_context(&parsed, custom_tokens);
    // Structured diagnostics: the pipeline's stderr writer is the one
    // collection point; capture it in json/sarif modes (text mode
    // never wraps), render once at the end, keep the text exit code.
    let format = flex_compiler_core::structdiag::DiagnosticsFormat::from_flag(
        parsed.diagnostics.diagnostics_format.as_deref(),
    );
    flex_compiler_core::structdiag::run_structured(
        format,
        "mxmlc",
        env!("CARGO_PKG_VERSION"),
        parsed.diagnostics_extras.diagnostics_output.as_deref(),
        stdout,
        stderr,
        |out, err| run_after_parse(&parsed, raw, &tokens, out, err),
    )
}

/// Post-parse driver body (config load → compile), split out of
/// [`run_inner`] so structured mode can wrap `stderr` once.
fn run_after_parse(
    parsed: &MxmlcArgs,
    raw: &[String],
    tokens: &TokenContext,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    // Watch composition is a usage error: reject before any config
    // load or compile, exactly like other command-line errors.
    if parsed.is_watch_mode()
        && let Err(code) = super::watch::validate_watch_composition(parsed, stdout, stderr)
    {
        return code;
    }
    let (config, config_texts, config_paths, targets) =
        match load_driver_config(parsed, tokens, raw, stdout, stderr) {
            Ok(loaded) => loaded,
            Err(code) => return code,
        };
    // Early CLI/config commit validation (reference `processConfiguration`
    // order): `Loading` is already on stdout, so failures add `StartMessage`
    // there and `{source}: Error: {body}` + the help suffix on stderr.
    if let Err(line) = super::validate::validate_cli(parsed, &config, &config_texts) {
        let _ = write!(stdout, "{}", super::help::start_message());
        let _ = writeln!(stderr, "{line}");
        let _ = write!(stderr, "{}", super::help::HELP_SUFFIX);
        return ExitCode::from(1);
    }
    if let Some(line) = super::validate_stage::include_library_error(parsed) {
        let _ = write!(stdout, "{}", super::help::start_message());
        let _ = writeln!(stderr, "{line}");
        let _ = write!(stderr, "{}", super::help::HELP_SUFFIX);
        return ExitCode::from(1);
    }
    // `ToolsConfiguration.validate` -es/-strict warning: logged before the
    // `-warnings` logger re-setup, so it prints even with
    // `-warnings=false`. The both/neither-model error lives in
    // `validate_cli` (`check_as3_es`).
    let cc = &config.compiler;
    if cc.strict.value && cc.es.value {
        let _ = writeln!(
            stderr,
            "Warning: -es=true and -strict=true. -strict is allowed, but may result in compiler errors for references to dynamic properties."
        );
    }
    // Deprecated `compiler.fonts.flash-type` (set on the command line)
    // warns at configuration commit, before the `-warnings` re-setup.
    if parsed.compiler.compiler_fonts_flash_type.is_some() {
        let _ = writeln!(
            stderr,
            "Warning: 'compiler.fonts.flash-type' has been deprecated since 3.0. Please use 'compiler.fonts.advanced-anti-aliasing'."
        );
    }
    // Watch mode: first compile identical to the branch below, then
    // poll-and-rebuild (dump/multi-target were rejected above).
    if parsed.is_watch_mode() {
        return super::watch::run_watch_loop(
            parsed,
            &config,
            &config_texts,
            &config_paths,
            tokens,
            stdout,
            stderr,
        );
    }
    if let Some(code) = super::dump_config::maybe_dump_config(parsed, &config, stdout, stderr) {
        return code;
    }
    // Multi-target mode (`--target` given): every spec against the one
    // shared config above, all attempted, aggregated exit code.
    if !parsed.output_extras.target.is_empty() {
        return super::multi_target::run_targets(
            &targets,
            &config,
            &config_texts,
            &config_paths,
            tokens,
            parsed,
            stdout,
            stderr,
        );
    }
    let target = targets.first().map_or("", |spec| spec.source.as_str());
    compile_target(
        &CompileRequest {
            target,
            config: &config,
            tokens,
            args: parsed,
            config_texts: &config_texts,
            config_paths: &config_paths,
            link_report: parsed.output_extras.link_report.as_deref(),
            output_override: None,
            ignore_shared_output: false,
            shared: None,
        },
        stdout,
        stderr,
    )
}
