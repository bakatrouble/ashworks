//! Translation from the modern `flex` surface to the exact argv the
//! `mxmlc` pipeline (`mxmlc_cli::cli::run`) consumes.
//!
//! General rules only, no per-flag behaviour beyond the mapping in
//! `docs/workflow/modern-cli.md`:
//!
//! - every value flag is emitted in `--flag=value` form (the form
//!   the pipeline's own project mode generates), so values starting
//!   with `-` or containing `=` survive intact;
//! - repeatable flags keep argv order, one emitted flag per use;
//! - flags are emitted in a fixed canonical order before any
//!   `--target` specs and positional targets (the pipeline rejects
//!   a positional/`--target` mix itself, with its own diagnostic);
//! - `check` adds `--check`; `build` never does;
//! - `dump-config` emits `--dump-config=<file>` in the `--output`
//!   slot (its `-o` names the dump file, not a SWF) and otherwise
//!   forwards like `build`, so the dump-then-proceed pipeline
//!   behaviour is inherited unchanged;
//! - `completions` has no pipeline argv: [`crate::run`] generates
//!   the script from the live clap `Command` and this module never
//!   delegates it;
//! - a positional target starting with `-` is shielded behind `--`.

use super::args::{Command, CommonArgs};

/// Translate a parsed `flex` command into the `mxmlc` argv (without
/// the program name) that [`crate::run`] forwards to the pipeline.
#[must_use]
pub fn command_argv(command: &Command) -> Vec<String> {
    match command {
        Command::Build(args) => argv_for(
            &args.common,
            args.output.as_deref(),
            None,
            false,
            &args.targets,
        ),
        Command::Check(args) => argv_for(&args.common, None, None, true, &args.targets),
        Command::DumpConfig(args) => {
            argv_for(&args.common, None, Some(&args.output), false, &args.targets)
        }
        // `completions` is generated from the live `Command` by
        // `crate::run`; it never reaches the pipeline, so it has
        // no argv here (`crate::translate` rejects it instead).
        Command::Completions(_) => Vec::new(),
    }
}

/// Build the pipeline argv for one subcommand shape. `output` is
/// the build SWF output and `dump_config` the dump-config dump
/// file; subcommands set at most one of them.
fn argv_for(
    common: &CommonArgs,
    output: Option<&str>,
    dump_config: Option<&str>,
    check: bool,
    targets: &[String],
) -> Vec<String> {
    let mut argv: Vec<String> = Vec::new();
    for value in &common.load_config {
        argv.push(format!("--load-config={value}"));
    }
    if let Some(project) = &common.project {
        argv.push(format!("--project={project}"));
    }
    if let Some(flexlib) = &common.flexlib {
        argv.push(format!("--flexlib={flexlib}"));
    }
    if let Some(configname) = &common.configname {
        argv.push(format!("--configname={configname}"));
    }
    if let Some(output) = output {
        argv.push(format!("--output={output}"));
    }
    if let Some(dump_config) = dump_config {
        argv.push(format!("--dump-config={dump_config}"));
    }
    if let Some(version) = &common.target_player {
        argv.push(format!("--target-player={version}"));
    }
    push_bool(&mut argv, "debug", common.debug);
    push_bool(&mut argv, "optimize", common.optimize);
    push_bool(&mut argv, "strict", common.strict);
    for value in &common.source_path {
        argv.push(format!("--source-path={value}"));
    }
    for value in &common.library_path {
        argv.push(format!("--compiler.library-path={value}"));
    }
    if let Some(format) = &common.diagnostics_format {
        argv.push(format!("--diagnostics-format={format}"));
    }
    if let Some(path) = &common.diagnostics_output {
        argv.push(format!("--diagnostics-output={path}"));
    }
    if check {
        argv.push("--check".to_string());
    }
    for value in &common.target {
        argv.push(format!("--target={value}"));
    }
    if targets.iter().any(|t| t.starts_with('-')) {
        argv.push("--".to_string());
    }
    argv.extend(targets.iter().cloned());
    argv
}

fn push_bool(argv: &mut Vec<String>, name: &str, value: Option<bool>) {
    if let Some(value) = value {
        argv.push(format!("--{name}={value}"));
    }
}
