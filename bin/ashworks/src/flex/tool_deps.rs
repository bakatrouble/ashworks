//! `ashworks deps`: the modern front end for the legacy
//! `swcdepends` tool.
//!
//! The legacy variable table is `flex_swc_deps::config::SCHEMA`
//! (the full `CommandLineConfiguration` tree plus the
//! `dependency.*` vars the dump reads). The modern surface
//! below exposes the variables the dependency dump actually
//! observes (path lists, target-player, RSL static-link pair,
//! the `dependency.show-*`/`types`/`minimize` switches,
//! warnings, dump-config) plus the shared invocation tokens;
//! spellings are the GNU forms of the canonical variable
//! names. The clap args translate to the library's canonical
//! legacy argv (`-compiler.library-path=…`, `+flexlib=…`
//! tokens, …) and run the `flex-swc-deps` library itself, so
//! config layering, validation, dump ordering and exit codes
//! are the legacy tool's own.
//!
//! The rest of `SCHEMA` stays reachable through
//! `--load-config` files exactly as on the legacy binary
//! (the library parses the full schema from files), and
//! legacy argv forms of the whole schema are forwarded
//! verbatim by [`run_legacy`] whenever `is_legacy_argv`
//! detects them; the variables not exposed as modern flags
//! are enumerated by the parity test against `SCHEMA`
//! itself, so the list cannot drift silently.
//!
//! `--json` parses the dump (header / dependency / extern
//! lines) into `{"swcs": [{"path", "dependencies":
//! [{"path", "externs": [{"script", "types"}]}]}]}` on
//! stdout; stderr (config errors, load failures) forwards
//! verbatim. A failed run (or an unparseable dump) falls back
//! to the lossless capture envelope.

use std::process::ExitCode;

use clap::Args as ClapArgs;

use super::kit_bridge;

/// `ashworks deps` arguments (the dump-observable subset of the
/// `swcdepends` schema; see module docs).
#[derive(Debug, ClapArgs)]
pub struct DepsArgs {
    /// Shared flexlib/configname tokens (`flex_config::defs`).
    #[command(flatten)]
    pub tokens: flex_config::defs::InvocationTokens,

    /// Shared target-player flag (`flex_config::defs`).
    #[command(flatten)]
    pub target_player: flex_config::defs::TargetPlayer,

    /// Config file(s) to layer (repeatable, in order).
    #[arg(long = "load-config", value_name = "filename")]
    pub load_config: Vec<String>,

    /// SWC library path (repeatable).
    #[arg(long = "library-path", value_name = "path")]
    pub library_path: Vec<String>,

    /// External (type-check-only) SWC library path (repeatable).
    #[arg(long = "external-library-path", value_name = "path")]
    pub external_library_path: Vec<String>,

    /// Source-path root (repeatable).
    #[arg(long = "source-path", value_name = "path")]
    pub source_path: Vec<String>,

    /// Locale (repeatable; expands `{locale}` in paths).
    #[arg(long = "locale", value_name = "locale")]
    pub locale: Vec<String>,

    /// Theme file (repeatable; `.swc` themes join the dump set).
    #[arg(long = "theme", value_name = "filename")]
    pub theme: Vec<String>,

    /// SWC to force-load into the group (repeatable).
    #[arg(long = "include-libraries", value_name = "library")]
    pub include_libraries: Vec<String>,

    /// SWC-to-RSL URL binding (repeatable,
    /// `swc,rsl-url[,failover]`; first value is the SWC).
    #[arg(long = "runtime-shared-library-path", value_name = "swc,rsl-url")]
    pub runtime_shared_library_path: Vec<String>,

    /// Statically link RSL SWCs (`[=true|false]`, bare = true;
    /// default true).
    #[arg(
        long = "static-link-runtime-shared-libraries",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub static_link_runtime_shared_libraries: Option<bool>,

    /// Show external scripts per dependency
    /// (`dependency.show-external-classes`).
    #[arg(
        long = "show-external-classes",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub show_external_classes: Option<bool>,

    /// Show external script types (`dependency.show-types`;
    /// implies `--show-external-classes`).
    #[arg(
        long = "show-types",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub show_types: Option<bool>,

    /// Desired dependency types (repeatable; restricts the
    /// computed set, `dependency.types`).
    #[arg(long = "types", value_name = "class")]
    pub types: Vec<String>,

    /// Restrict the dump to SWCs whose location ends with a
    /// given suffix (repeatable, `dependency.show-swcs`).
    #[arg(long = "show-swcs", value_name = "suffix")]
    pub show_swcs: Vec<String>,

    /// Minimize the dependency set (`=true|false`, bare =
    /// true; default true, `dependency.minimize-dependency-set`).
    #[arg(
        long = "minimize-dependency-set",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub minimize_dependency_set: Option<bool>,

    /// Emit compiler warnings (`=true|false`, bare = true).
    #[arg(
        long = "warnings",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub warnings: Option<bool>,

    /// Write the effective configuration dump to this file.
    #[arg(long = "dump-config", value_name = "filename")]
    pub dump_config: Option<String>,

    /// Replace stdout with a JSON document (stderr
    /// diagnostics are forwarded verbatim).
    #[arg(long)]
    pub json: bool,

    /// Diagnostics render format (modern `ashworks` surface,
    /// ; consumed by this front end, never forwarded
    /// to the library argv).
    #[arg(long = "diagnostics-format", value_name = "format", value_parser = ["pretty", "short", "json", "text"])]
    pub diagnostics_format: Option<String>,
}

fn each(sink: &mut Vec<String>, name: &str, values: &[String]) {
    for value in values {
        sink.push(format!("-{name}={value}"));
    }
}

fn maybe(sink: &mut Vec<String>, name: &str, value: Option<bool>) {
    if let Some(value) = value {
        sink.push(format!("-{name}={value}"));
    }
}

/// The legacy argv equivalent of the modern args (canonical
/// `=` forms; tokens in launcher `+name=value` form).
fn legacy_argv(args: &DepsArgs) -> Vec<String> {
    let mut translated: Vec<String> = Vec::new();
    if let Some(flexlib) = &args.tokens.flexlib {
        translated.push(format!("+flexlib={flexlib}"));
    }
    if let Some(configname) = &args.tokens.configname {
        translated.push(format!("+configname={configname}"));
    }
    if let Some(target_player) = &args.target_player.target_player {
        translated.push(format!("-target-player={target_player}"));
    }
    each(&mut translated, "load-config", &args.load_config);
    each(&mut translated, "compiler.library-path", &args.library_path);
    each(
        &mut translated,
        "compiler.external-library-path",
        &args.external_library_path,
    );
    each(&mut translated, "compiler.source-path", &args.source_path);
    each(&mut translated, "compiler.locale", &args.locale);
    each(&mut translated, "compiler.theme", &args.theme);
    each(
        &mut translated,
        "compiler.include-libraries",
        &args.include_libraries,
    );
    each(
        &mut translated,
        "runtime-shared-library-path",
        &args.runtime_shared_library_path,
    );
    maybe(
        &mut translated,
        "static-link-runtime-shared-libraries",
        args.static_link_runtime_shared_libraries,
    );
    maybe(
        &mut translated,
        "dependency.show-external-classes",
        args.show_external_classes,
    );
    maybe(&mut translated, "dependency.show-types", args.show_types);
    each(&mut translated, "dependency.types", &args.types);
    each(&mut translated, "dependency.show-swcs", &args.show_swcs);
    maybe(
        &mut translated,
        "dependency.minimize-dependency-set",
        args.minimize_dependency_set,
    );
    maybe(&mut translated, "warnings", args.warnings);
    if let Some(dump_config) = &args.dump_config {
        translated.push(format!("-dump-config={dump_config}"));
    }
    translated
}

/// Parse the dump text (the `flex-swc-deps` run tail's line
/// grammar) into the JSON document; `None` when a dump-shaped
/// line does not parse (the caller falls back to the
/// envelope). Pre-dump progress lines (`Loading …`) are
/// skipped until the first header.
fn parse_dump(stdout: &str) -> Option<Vec<serde_json::Value>> {
    let mut swcs: Vec<serde_json::Value> = Vec::new();
    let mut seen_header = false;
    for line in stdout.lines() {
        if !seen_header {
            // A header is a non-indented line ending ':'; other
            // leading lines are progress text.
            if line.ends_with(':') && !line.starts_with([' ', '\t']) {
                seen_header = true;
                swcs.push(serde_json::json!({"path": &line[..line.len() - 1], "dependencies": []}));
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("\t\t") {
            let current = swcs.last_mut()?;
            let deps = current["dependencies"].as_array_mut()?;
            let last = deps.last_mut()?;
            let (script, types) = match rest.split_once('\t') {
                Some((script, tail)) => (
                    script,
                    tail.split_whitespace()
                        .map(str::to_string)
                        .collect::<Vec<_>>(),
                ),
                None => (rest, Vec::new()),
            };
            last["externs"]
                .as_array_mut()?
                .push(serde_json::json!({"script": script, "types": types}));
        } else if let Some(dep) = line.strip_prefix('\t') {
            let current = swcs.last_mut()?;
            current["dependencies"]
                .as_array_mut()?
                .push(serde_json::json!({"path": dep, "externs": []}));
        } else if line.ends_with(':') && !line.starts_with([' ', '\t']) {
            swcs.push(serde_json::json!({"path": &line[..line.len() - 1], "dependencies": []}));
        } else if !line.is_empty() {
            return None;
        }
    }
    Some(swcs)
}

/// Run legacy `swcdepends` argv verbatim over the
/// `flex-swc-deps` library (the former standalone binary's
/// exact surface, in legacy diagnostics rendering).
pub(crate) fn run_legacy(
    argv: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: super::diag_render::ModernDiag,
) -> ExitCode {
    let code = kit_bridge::run_kit(flex_swc_deps::run, argv, stdout, stderr, diag);
    kit_bridge::report_ids_stats(stderr);
    code
}

/// Run `ashworks deps`: delegate to the `flex-swc-deps` library
/// over the translated legacy argv.
pub(crate) fn run(
    args: &DepsArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: super::diag_render::ModernDiag,
) -> ExitCode {
    let code = run_modern(args, stdout, stderr, diag);
    kit_bridge::report_ids_stats(stderr);
    code
}

fn run_modern(
    args: &DepsArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: super::diag_render::ModernDiag,
) -> ExitCode {
    let translated = legacy_argv(args);
    if !args.json {
        return kit_bridge::run_kit(flex_swc_deps::run, &translated, stdout, stderr, diag);
    }
    let (code, captured_out, captured_err) =
        kit_bridge::capture_kit(flex_swc_deps::run, &translated, diag);
    match (code, parse_dump(&captured_out)) {
        (0, Some(swcs)) => {
            let _ = write!(stderr, "{captured_err}");
            kit_bridge::write_json_stdout(
                stdout,
                &serde_json::json!({
                    "tool": "deps",
                    "success": true,
                    "exit_code": 0,
                    "swcs": swcs,
                }),
            );
        }
        _ => kit_bridge::write_json_stdout(
            stdout,
            &kit_bridge::envelope("deps", code, &captured_out, &captured_err),
        ),
    }
    ExitCode::from(code)
}
