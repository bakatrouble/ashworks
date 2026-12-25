//! `mxmlc`: `bin/mxmlc` equivalent — arg parsing, `flexlib`
//! resolution, config layering, single-file compile pipeline, exit codes.
//!
//! Resolution order (mirrors `Mxmlc.processConfiguration`):
//! baked-in defaults (`DefaultsConfigurator`) < each `--load-config` file
//! (or `${flexlib}/${configname}-config.xml` when the flag is absent) <
//! optional `<target>-config.xml` next to the file-spec < CLI flags.
//! `--dump-config` writes the resolved subset and exits 0
//! (`FileConfigurator.formatBuffer` equivalent for covered fields).
//!
//! Compilation (single-file, Phase-1 scope): the file-spec extension picks
//! the sub-compiler (`.as` / `.mxml` / `.css`; everything else is an
//! honest `Unsupported file type` rejection like the reference). The real
//! `flex-compiler-core` driver runs the real adapters
//! (`AscAdapter` / `MxmlAdapter` / `CssAdapter` / `SwcAdapter`, WebTierAPI
//! order) over the target plus staged extras — MXML custom-component
//! siblings (manifest / `foo.bar.*` namespace mapping over the expanded
//! source path), theme stylesheets, and locale RB SWCs — with
//! `DependencyPreLink` + framework-SWC symbol seeding, then the real
//! `flex-linker` links the dependency closure's real `library.swf` ABCs
//! (via `SwcContext`/`LibrarySwfIndex`, extern linkage honoured) into a
//! FlexMovie SWF (frame-1 loader/bootstrap + frame-2 application for Flex
//! applications, single frame otherwise — see the `movie` module) plus a
//! structural link-report.
//!
//! Multi-target mode (`--target=<source>[=<output>]`, repeatable — the
//! `multi_target` module): one invocation compiles every target
//! sequentially against one shared resolved config and shared immutable
//! loads, attempts all targets, and exits with the total error count.
//! Bare file-specs keep the reference single-target behavior above
//! byte-for-byte.
//! Exit code on diagnostics mirrors the reference rule: exit == number of
//! `Error:` lines. Compiled-unit ABC bytes are still the linker's minimal
//! placeholder (the `abc` encoder plugs into `generate` later) and asset
//! tags are still stubs, so SWF payload bytes and link-report structure do
//! NOT match the reference.

pub mod adapters;
pub mod all_warnings;
pub mod arg_defs;
pub mod asc_blocks;
pub mod assemble;
mod assemble_roots;
mod assemble_write;
pub mod cache_wire;
pub mod check_validate;
pub mod closure;
mod command_line;
pub mod compile;
pub mod component_warn;
pub mod diagnostics;
pub mod drive;
pub mod drive_errors;
pub mod drive_keep_config;
pub mod drive_post;
pub mod driver;
pub(crate) mod driver_typed;
pub(crate) mod dump_config;
pub mod early_exit;
pub mod framework;
pub mod help;
pub mod jobs_flag;
pub mod layer;
pub mod link_report;
pub mod locale_paths;
pub mod meta_flags;
pub mod movie_emit;
mod movie_progress;
pub mod multi_target;
pub mod optimizer_flags;
pub mod overrides;
pub mod project;
pub mod report_externs;
pub mod report_local;
pub mod report_parts;
pub mod report_pres;
pub mod resource_module;
mod root_class;
pub mod root_text;
pub(crate) mod shared_loads;
pub mod source_path_check;
pub mod stage;
pub mod stage_roots;
pub(crate) mod stage_rsl;
pub mod text_scan;
pub mod text_warnings;
pub mod unit_embeds;
pub mod validate;
pub mod validate_stage;
mod validate_versions;
pub mod watch;
pub(crate) mod xfl_publish;
pub(crate) mod xfl_renumber;
pub(crate) mod xfl_script_files;
pub(crate) mod xfl_sources;
pub(crate) mod xfl_target;

use std::process::ExitCode;

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use driver_typed::{DiagnosticCollector, collect_block};

pub fn run(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let collector = DiagnosticCollector::new();
    run_with_records(raw, stdout, stderr, &collector)
}

/// [`run`] collecting every typed diagnostic record this invocation
/// emits, in stderr order.
pub(crate) fn run_with_records(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: &DiagnosticCollector,
) -> ExitCode {
    let local = DiagnosticCollector::new();
    let code = run_collect(raw, stdout, stderr, &local);
    records.extend(local.take());
    code
}

fn run_collect(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: &DiagnosticCollector,
) -> ExitCode {
    // `+token [value]` pre-scan (`CommandLineConfigurator` START mode
    // `+`/`++` branch, `CommandLineConfigurator.java:104-140`): token
    // definitions are buffer substitutions, never file specs. Forms:
    // `+name=value` / `++name=value` (dropped, recorded), and bare
    // `+name value` (next arg consumed as the value; no consumable
    // next arg is `no value provided for token`, no Loading line,
    // `StartMessage` only, exit 1). `flexlib`/`configname` keep their
    // existing normalize paths.
    let (filtered, custom_tokens) = match extract_plus_tokens(raw) {
        Ok(pair) => pair,
        Err(name) => {
            let block = DiagnosticBlock::file_line(
                "command line",
                ReportedSeverity::Error,
                format!("no value provided for token '{name}'"),
            )
            .with_code(ReportedCode::Usage);
            let _ = write!(stdout, "{}", help::start_message());
            let _ = write!(stderr, "{}\n{}", block.render(), help::HELP_SUFFIX);
            collect_block(Some(records), &block);
            return ExitCode::from(1);
        }
    };
    let had_bare = filtered.len() != raw.len()
        && raw.iter().any(|a| {
            a.starts_with('+')
                && !a.starts_with("++")
                && !a.contains('=')
                && a.len() > 1
                && a[1..]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        });
    // `--convert-config` (port-only): layered `flex-config.xml` ->
    // `ashworks.toml`, then exit. Checked before project mode so project
    // auto-discovery never hijacks a conversion invocation.
    if let Some(code) =
        project::convert::maybe_run_convert(&filtered, stdout, stderr, &custom_tokens, records)
    {
        return code;
    }
    // `ashworks.toml` project mode (explicit `--project`, or discovery when
    // no file-spec was given): each resolved target compiles through its
    // own `run` below exactly like the equivalent CLI flags. `None`
    // falls through to the ordinary driver unchanged.
    if let Some(code) =
        project::maybe_run_project(&filtered, stdout, stderr, &custom_tokens, records)
    {
        return code;
    }
    driver::run_after_prescan(
        &filtered,
        stdout,
        stderr,
        !had_bare,
        &custom_tokens,
        records,
    )
}

/// `bin/amxmlc` equivalent: the reference launcher execs
/// `mxmlc +configname=air "$@"` (`bin/amxmlc` shell script), so AIR
/// compiles load `${flexlib}/air-config.xml` instead of the flex
/// preset. A user-supplied configname anywhere in argv wins (Java
/// token buffer, last set wins — the script puts `+configname=air`
/// first); the port's duplicate-token rule errors when both are
/// present, so inject only when the user named none.
pub fn run_air(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    if ash_config::normalize::has_configname_token(raw) {
        return run(raw, stdout, stderr);
    }
    let mut argv: Vec<String> = Vec::with_capacity(raw.len() + 1);
    argv.push("+configname=air".to_string());
    argv.extend(raw.iter().cloned());
    run(&argv, stdout, stderr)
}

/// Split `+name[=value]` / `++name[=value]` token definitions out of
/// the raw argv (before `--`). Returns the filtered argv plus the
/// `(name, value)` tokens in argv order; `Err(name)` for a bare token
/// with no consumable value (the reference `InsufficientArgs` shape).
/// `flexlib`/`configname` stay in the argv for their normalize paths.
type PlusTokens = (Vec<String>, Vec<(String, String)>);

pub(crate) fn extract_plus_tokens(raw: &[String]) -> Result<PlusTokens, String> {
    let mut filtered: Vec<String> = Vec::with_capacity(raw.len());
    let mut tokens: Vec<(String, String)> = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let arg = &raw[i];
        if arg == "--" {
            filtered.extend(raw[i..].iter().cloned());
            break;
        }
        let Some((name, value)) = parse_plus_token(arg) else {
            filtered.push(arg.clone());
            i += 1;
            continue;
        };
        if name == "flexlib" || name == "configname" {
            filtered.push(arg.clone());
            i += 1;
            continue;
        }
        if let Some(value) = value {
            tokens.push((name, value));
        } else {
            // Bare `+name`: the next arg is consumed as the token value
            // even when it looks like a target (`InsufficientArgs` when
            // nothing consumable follows).
            let Some(next) = raw
                .get(i + 1)
                .filter(|a| !a.starts_with('-') && !a.starts_with('+'))
            else {
                return Err(name);
            };
            tokens.push((name, next.clone()));
            i += 1;
        }
        i += 1;
    }
    Ok((filtered, tokens))
}

/// Parse one `+name[=value]` / `++name[=value]` argv word; `None` when
/// it is not a token definition (`CommandLineConfigurator.java:104-140`:
/// one or two leading `+`, then a name, optional `=value`).
fn parse_plus_token(arg: &str) -> Option<(String, Option<String>)> {
    let rest = arg.strip_prefix("++").or_else(|| arg.strip_prefix('+'))?;
    if rest.is_empty() {
        return None;
    }
    match rest.find('=') {
        Some(eq) => {
            let name = &rest[..eq];
            if name.is_empty() {
                return None;
            }
            Some((name.to_string(), Some(rest[eq + 1..].to_string())))
        }
        None => {
            if rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                Some((rest.to_string(), None))
            } else {
                None
            }
        }
    }
}

/// Pull the unknown flag name out of a clap error (`--foo` → `foo`).
pub(crate) fn extract_unknown_var(msg: &str) -> Option<String> {
    for line in msg.lines() {
        if let Some(at) = line.find("unexpected argument") {
            let rest = &line[at..];
            if let Some(q1) = rest.find('\'') {
                let after = &rest[q1 + 1..];
                if let Some(q2) = after.find('\'') {
                    let mut name = after[..q2].to_string();
                    name = name.trim_start_matches('-').to_string();
                    name = name.trim_start_matches('-').to_string();
                    if let Some(eq) = name.find('=') {
                        name.truncate(eq);
                    }
                    if !name.is_empty() && name != "mxmlc" {
                        return Some(name);
                    }
                }
            }
        }
    }
    None
}

/// Pull the duplicated flag name from clap's `cannot be used multiple
/// times` (`--compiler.debug[=<bool>]` → `compiler.debug`; with
/// `require_equals` clap renders the value as `[=<bool>]`, without it as
/// ` <bool>` — both are stripped).
pub(crate) fn extract_dup_var(msg: &str) -> Option<String> {
    for line in msg.lines() {
        if line.contains("cannot be used multiple times") {
            if let Some(q1) = line.find('\'') {
                let after = &line[q1 + 1..];
                if let Some(q2) = after.find('\'') {
                    let mut name = after[..q2].to_string();
                    // Clap renders `--flag <value>` or `--flag[=<value>]`;
                    // keep the flag part.
                    if let Some(sp) = name.find(' ') {
                        name.truncate(sp);
                    }
                    if let Some(bracket) = name.find('[') {
                        name.truncate(bracket);
                    }
                    name = name.trim_start_matches('-').to_string();
                    name = name.trim_start_matches('-').to_string();
                    if !name.is_empty() {
                        return Some(name);
                    }
                }
            }
            // Fallback: `--flag` without quotes.
            for token in line.split_whitespace() {
                let clean = token.trim_matches(|c| c == '\'' || c == '`');
                let clean = clean.trim_start_matches('-');
                let clean = clean.trim_start_matches('-');
                if !clean.is_empty() && clean.contains('.') {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

/// `true` when a flag appears between two file specs in `raw`
/// (`InterspersedDefaults`). `file_specs` are the parsed
/// positionals in order; options after `--` do not count.
pub(crate) fn is_interspersed(raw: &[String], file_specs: &[String]) -> bool {
    if file_specs.len() < 2 {
        return false;
    }
    // Locate each file spec in raw order (first occurrence chain).
    let mut indices: Vec<usize> = Vec::new();
    let mut cursor = 0;
    for spec in file_specs {
        if let Some(rel) = raw[cursor..].iter().position(|a| a == spec) {
            indices.push(cursor + rel);
            cursor += rel + 1;
        } else {
            return false;
        }
    }
    let (&first, &last) = (indices.first().unwrap_or(&0), indices.last().unwrap_or(&0));
    if last <= first {
        return false;
    }
    let mut seen_dashdash = false;
    for arg in &raw[..first] {
        if arg == "--" {
            seen_dashdash = true;
        }
    }
    if seen_dashdash {
        return false;
    }
    for arg in &raw[first + 1..last] {
        if arg == "--" {
            return false;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            return true;
        }
    }
    false
}
