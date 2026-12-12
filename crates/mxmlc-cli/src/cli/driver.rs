//! CLI driver: parse args, early exits, config load, target pick,
//! dump-config side effect, then compile. Split from [`super`] (layout cap).

use std::process::ExitCode;

use clap::Parser as _;

use super::args::{Args, normalize_java_flags};
use super::compile::{CompileRequest, compile_target};
use super::help::version_string;
use super::layer::{resolve_config, token_context};
use super::{extract_dup_var, extract_unknown_var, is_interspersed};
use flex_config::{FlexConfig, TokenContext};

/// Parse CLI args; on clap failure emit the reference `StartMessage` +
/// config-variable error and return the exit code.
fn parse_cli_args(
    args: Vec<String>,
    append: bool,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<Args, ExitCode> {
    // `AmbiguousParse`: `-compiler.locale en_US Hello.as` cannot be split
    // between the list option and the default file specs.
    if let Some(var) = super::args::ambiguous_list_var(&args) {
        let _ = write!(stdout, "{}", super::help::start_message());
        let _ = write!(
            stderr,
            "command line: Error: ambiguous argument list; unable to determine where '{var}' parameters end, and default 'file-specs' parameters begin.  Use '--' to terminate the parameter list, or perhaps use the '-{var}=val[,val]+' syntax instead.\n{}",
            super::help::HELP_SUFFIX
        );
        return Err(ExitCode::from(1));
    }
    match Args::try_parse_from(std::iter::once("mxmlc-cli".to_string()).chain(args)) {
        Ok(mut parsed) => {
            parsed.load_config_append = append;
            // `-define` arity is a CLI-parse error in the reference
            // (`IncorrectArgumentCount`, no `Loading` line): values that do
            // not split into exactly 2 comma parts fail before any config
            // file loads. Shape errors (`BadDefinition`) surface later at
            // commit time instead.
            for value in parsed
                .swc
                .dotted
                .define
                .iter()
                .chain(parsed.swc.dotted.compiler_define.iter())
            {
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
            // Duplicate single-set variables (`x23`): clap reports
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

/// Collect bare `-help word` values clap may have placed in file_specs
/// (space form): anything after `-help` that is not a flag is a keyword.
fn collect_help_keywords(raw: &[String], pos: usize, keywords: &mut Vec<String>) {
    for extra in &raw[pos + 1..] {
        if extra.starts_with('+') {
            break;
        }
        // `-debug` is keyword `debug` (leading dashes stripped
        // like `Mxmlc.processHelp`); a new `-flag=value` option
        // ends the keyword run.
        if extra.starts_with('-') {
            if extra.contains('=') {
                break;
            }
            let stripped = extra.trim_start_matches('-');
            if stripped.is_empty() {
                break;
            }
            keywords.push(stripped.to_string());
            continue;
        }
        keywords.push(extra.clone());
    }
}

/// `-help [keywords]` / `-version` early exits (`Mxmlc.processHelp`).
/// Returns `Some(code)` when the driver should stop.
fn early_exit(parsed: &Args, raw: &[String], stdout: &mut dyn std::fmt::Write) -> Option<ExitCode> {
    if !parsed.help.is_empty() || raw.iter().any(|a| a == "-help" || a == "--help") {
        let mut keywords: Vec<String> = parsed.help.clone();
        if keywords.is_empty()
            && let Some(pos) = raw.iter().position(|a| a == "-help" || a == "--help")
        {
            collect_help_keywords(raw, pos, &mut keywords);
        }
        let _ = write!(stdout, "{}", super::help::render_help(&keywords));
        return Some(ExitCode::SUCCESS);
    }
    if parsed.version {
        let _ = write!(stdout, "{}", version_string());
        return Some(ExitCode::SUCCESS);
    }
    None
}

/// Load the layered config, print the reference `Loading ...` lines, and
/// validate exactly one file-spec (`Mxmlc`: OnlyOneSource /
/// MustSpecifyTarget). Returns the config, its raw texts, and the target.
fn load_driver_config(
    parsed: &Args,
    tokens: &TokenContext,
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(FlexConfig, Vec<String>, String), ExitCode> {
    // File-spec check needs the target; but the reference loads the default
    // config first (Loading line) even when the spec is missing (h19).
    // Interspersed defaults (`u12`) fail during command-line parse, before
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
    let dummy = parsed.file_specs.first().map_or("", String::as_str);
    let (config, config_texts, loaded) = match resolve_config(parsed, tokens, dummy, stdout, stderr)
    {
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
    // Targetless resource-module compile: no file-specs plus
    // `-include-resource-bundles` generates a module source; an
    // unresolvable bundle errors here (after `Loading`, no banner).
    if parsed.file_specs.is_empty() && !parsed.swc.include_resource_bundles.is_empty() {
        let bundles: Vec<String> = parsed
            .swc
            .include_resource_bundles
            .iter()
            .flat_map(|v| {
                v.split(',')
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .map(ToString::to_string)
            })
            .collect();
        let locales = config.compiler.locale.value.clone();
        for bundle in &bundles {
            if !super::resource_module::bundle_resolvable(bundle, &locales, &parsed.source_path) {
                if locales.len() == 1 {
                    let _ = writeln!(
                        stderr,
                        "Error: Unable to resolve resource bundle \"{bundle}\" for locale \"{}\".",
                        locales[0]
                    );
                } else {
                    let _ = writeln!(
                        stderr,
                        "Error: Unable to resolve resource bundle \"{bundle}\"."
                    );
                }
                return Err(ExitCode::from(1));
            }
        }
        let generated = super::resource_module::generate_resource_module(&bundles, &locales);
        return Ok((config, config_texts, generated));
    }
    // Exactly one file-spec (`Mxmlc`: OnlyOneSource / MustSpecifyTarget).
    let target: String = match parsed.file_specs.as_slice() {
        [one] => one.clone(),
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
            // Interspersed defaults (`u12`): a flag between two file specs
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
    Ok((config, config_texts, target))
}

/// `-dump-config` side effect (reference `h16` dumps then links).
/// Returns `Some(code)` when the driver should stop.
fn maybe_dump_config(
    parsed: &Args,
    config: &FlexConfig,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Option<ExitCode> {
    let dump_path = parsed.dump_config.as_ref()?;
    let dumped = config.dump_xml();
    // Reference prints the dump path as given (relative `dump.xml`,
    // not the runner-rewritten absolute); relativize against the
    // workdir when inside it.
    let shown = std::env::current_dir().ok().and_then(|cwd| {
        dump_path
            .strip_prefix(&cwd)
            .ok()
            .map(std::path::Path::to_path_buf)
    });
    let shown = shown.as_deref().unwrap_or(dump_path);
    let _ = writeln!(stdout, "Writing configuration dump to {}", shown.display());
    if std::fs::write(dump_path, &dumped).is_err() {
        // Reference `r22`: `Error: unable to open 'sub/dump.xml'`
        // with `StartMessage` already on stdout.
        let _ = write!(stdout, "{}", super::help::start_message());
        let shown_str = shown.display().to_string();
        let _ = write!(
            stderr,
            "Error: unable to open '{shown_str}'\n{}",
            super::help::HELP_SUFFIX
        );
        return Some(ExitCode::from(1));
    }
    // Fall through to compile (reference `h16` dumps then links).
    None
}

/// Inner driver (pre-scan done): `check_raw_append` gates the `+=` probe so
/// the recursive `+token` path skips it (it already filtered).
pub(crate) fn run_inner(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    check_raw_append: bool,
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
    let tokens = token_context(&parsed);
    let (config, config_texts, target) =
        match load_driver_config(&parsed, &tokens, raw, stdout, stderr) {
            Ok(loaded) => loaded,
            Err(code) => return code,
        };
    // Early CLI/config commit validation (reference `processConfiguration`
    // order): `Loading` is already on stdout, so failures add `StartMessage`
    // there and `{source}: Error: {body}` + the help suffix on stderr.
    if let Err(line) = super::validate::validate_cli(&parsed, &config, &config_texts) {
        let _ = write!(stdout, "{}", super::help::start_message());
        let _ = writeln!(stderr, "{line}");
        let _ = write!(stderr, "{}", super::help::HELP_SUFFIX);
        return ExitCode::from(1);
    }
    if let Some(line) = super::validate_stage::include_library_error(&parsed) {
        let _ = write!(stdout, "{}", super::help::start_message());
        let _ = writeln!(stderr, "{line}");
        let _ = write!(stderr, "{}", super::help::HELP_SUFFIX);
        return ExitCode::from(1);
    }
    // `ToolsConfiguration.validate` -es/-strict warning: logged before the
    // `-warnings` logger re-setup, so it prints even with
    // `-warnings=false` (h21). The both/neither-model error lives in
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
    if parsed.swc.dotted.compiler_fonts_flash_type.is_some() {
        let _ = writeln!(
            stderr,
            "Warning: 'compiler.fonts.flash-type' has been deprecated since 3.0. Please use 'compiler.fonts.advanced-anti-aliasing'."
        );
    }
    if let Some(code) = maybe_dump_config(&parsed, &config, stdout, stderr) {
        return code;
    }
    compile_target(
        &CompileRequest {
            target: &target,
            config: &config,
            tokens: &tokens,
            args: &parsed,
            config_texts: &config_texts,
            link_report: parsed.link_report.as_deref(),
        },
        stdout,
        stderr,
    )
}
