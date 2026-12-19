//! `swcdepends-cli`: `bin/swcdepends` equivalent — port of
//! `flex2.tools.SwcDependencies` (FLEX-36 slice 2).
//!
//! Lists SWC-to-SWC dependencies: the committed
//! `compiler.library-path` (+ excluded, theme `.swc`s and
//! include-libraries) are loaded as one SWC group, externals
//! are resolved across the group, and the topological dump is
//! printed in the reference format. The full mxmlc
//! configuration surface is honored for parsing, config-file
//! layering, commit-time validation and `-dump-config`; see
//! `docs/workflow/small-tools.md` for the behavior map and
//! the documented divergences (reference commit order is
//! nondeterministic for multi-error configs, `tools-locale`
//! message localization is not applied, and the launcher's
//! `+flexlib` injection is modeled by the token argument or
//! `$FLEX_HOME/frameworks`).

pub mod config;
pub mod deps;
pub mod dump;
pub mod help;
pub mod javahash;
pub mod swc_load;
mod validate;

use crate::config::{Buffer, ConfigError, peek_values};
use crate::help::{HELP_SUFFIX, VERSION_LINE};
use flex_cli_kit::flags::help_keywords;
use flex_cli_kit::report::Reporter;
use flex_cli_kit::{ExitCode, Invocation};

const PROGRAM: &str = "swcdepends";

/// Run the tool over the invocation; returns the exit code
/// (`ThreadLocalToolkit.errorCount()` in Java).
pub fn run(inv: &mut Invocation<'_>) -> ExitCode {
    let args = inv.arg_strings();
    let flex_home = inv.env().var("FLEX_HOME");
    let mut rep = inv.reporter();
    let mut buf = Buffer::with_defaults();
    // First CLI parse (peek for flexlib/load-config/version/help).
    if let Err(e) = buf.parse_cli(&args) {
        return parse_error_exit(&e, &mut rep);
    }
    // flexlib token: buffer token (launcher `+flexlib=...` or a
    // `-Dflexlib` system property), else $FLEX_HOME/frameworks
    // (the launcher injection), else ".".
    if !buf.has_token("flexlib") {
        let flexlib = match &flex_home {
            Some(home) if !home.is_empty() => format!("{home}/frameworks"),
            _ => ".".to_string(),
        };
        buf.set_token("flexlib", &flexlib);
    }
    if !buf.has_token("framework") {
        buf.set_token("framework", "halo");
    }
    if !buf.has_token("configname") {
        buf.set_token("configname", "flex");
    }
    if !buf.has_token("build.number") {
        buf.set_token("build.number", "20171115");
    }
    if buf.has_var("version") {
        let _ = write!(rep.stdout(), "{VERSION_LINE}");
        return ExitCode::Success;
    }
    if buf.has_var("help") {
        let values = buf.var_values("help").map_or_else(Vec::new, |vals| {
            vals.iter()
                .flat_map(|v| v.args.iter().cloned())
                .collect::<Vec<String>>()
        });
        let keywords = help_keywords(values);
        let _ = write!(rep.stdout(), "{}", help::render(&keywords));
        return ExitCode::Success;
    }

    // Load -load-config files (defaults + CLI peek values).
    let configs = match peek_values(&buf, "load-config") {
        Ok(v) => v.unwrap_or_default(),
        Err(e) => return config_error_exit(&e, &mut rep),
    };
    for cv in &configs {
        for path in &cv.args {
            match validate::load_config_arg(&mut buf, path, cv, rep.stdout()) {
                Ok(()) => {}
                Err(e) => return config_error_exit(&e, &mut rep),
            }
        }
    }

    // Project file: <target>-config.xml beside the last
    // -file-specs value, if it resolves.
    if let Some(project) = validate::project_config_path(&buf)
        && let Ok(Some((text, canonical, parent))) = validate::read_resolved(&project, None)
        && let Err(e) =
            config::load_config_file(&mut buf, &text, &canonical, parent.as_deref(), rep.stdout())
    {
        return config_error_exit(&e, &mut rep);
    }

    // Command line re-parsed on top of files/defaults.
    buf.clear_source_vars("command line");
    if let Err(e) = buf.parse_cli(&args) {
        return parse_error_exit(&e, &mut rep);
    }

    let committed = match config::commit_buffer(&buf) {
        Ok(c) => c,
        Err(e) => return config_error_exit(&e, &mut rep),
    };

    // ToolsConfiguration.validate + target check.
    let validated = {
        let (out, err) = rep.split();
        validate::validate(&buf, &committed, out, err)
    };
    match validated {
        Ok(()) => {}
        Err(e) => return config_error_exit(&e, &mut rep),
    }

    run_dump(&committed, &mut rep)
}

fn parse_error_exit(e: &config::ParseError, rep: &mut Reporter<'_>) -> ExitCode {
    match e {
        config::ParseError::Config(ce) => config_error_exit(ce, rep),
        config::ParseError::Npe => {
            rep.error_blank(config::NPE_MESSAGE);
            ExitCode::Failure
        }
    }
}

/// `Mxmlc.processConfigurationException`: the logger line
/// (`{source}({line}): Error: {msg}` + excerpt for file
/// sources, blank-line terminated) plus the help suffix for
/// command-line / source-less errors.
fn config_error_exit(e: &ConfigError, rep: &mut Reporter<'_>) -> ExitCode {
    let mut line = String::new();
    if let Some(src) = &e.source {
        line.push_str(src);
        if e.line >= 0 {
            line.push('(');
            line.push_str(&e.line.to_string());
            line.push(')');
        }
        line.push_str(": ");
    }
    line.push_str("Error: ");
    line.push_str(&e.message);
    if e.source.is_some() && e.line >= 0 {
        let src = e.source.as_deref().unwrap_or_default();
        line.push_str("\n\n");
        line.push_str(&config::excerpt_line(src, e.line));
    }
    let _ = writeln!(rep.stderr(), "{line}");
    let _ = writeln!(rep.stderr());
    if e.wants_help_suffix() {
        let _ = write!(rep.stderr(), "{HELP_SUFFIX}");
    }
    ExitCode::Failure
}

fn run_dump(committed: &config::Committed, rep: &mut Reporter<'_>) -> ExitCode {
    let mut paths: Vec<String> = Vec::new();
    paths.extend(committed.library_path.iter().cloned());
    paths.extend(committed.external_library_path.iter().cloned());
    paths.extend(committed.rsl_excluded());
    for theme in &committed.theme_files {
        #[expect(
            clippy::case_sensitive_file_extension_comparisons,
            reason = "Java String.endsWith('.swc') is case-sensitive here (SwcDependencies.java:109)"
        )]
        if theme.ends_with(".swc") {
            paths.push(theme.clone());
        }
    }
    paths.extend(committed.include_libraries.iter().cloned());

    let group = match swc_load::load_group(&paths, committed.warnings, rep.stderr()) {
        Ok(g) => g,
        Err(swc_load::LoadFailure::Logged) => return ExitCode::Failure,
        Err(swc_load::LoadFailure::Silent) => return ExitCode::Success,
    };

    let desired: Option<Vec<String>> = if committed.desired_types.is_empty() {
        None
    } else {
        Some(committed.desired_types.clone())
    };
    // SwcExternalScriptInfoImpl.addScriptDependencyType throws a
    // message-less NPE for a typeless dep on an external script
    // (SwcExternalScriptInfoImpl.java:86); the tool's Throwable
    // catch logs "Error: null" and exits 1 before any dump.
    if desired.is_none() && has_typeless_external(&group) {
        rep.error_blank("null");
        return ExitCode::Failure;
    }
    let info = deps::compute(&group, desired.as_deref(), committed.minimize);

    for &idx in &info.order {
        let loc = &group[idx].location;
        if !committed.show_swcs.is_empty()
            && !committed
                .show_swcs
                .iter()
                .any(|s| loc == s || loc.ends_with(s.as_str()))
        {
            continue;
        }
        let _ = writeln!(rep.stdout(), "{loc}:");
        for dep_idx in info.dependencies_of(idx) {
            let dep_loc = &group[dep_idx].location;
            let _ = writeln!(rep.stdout(), "\t{dep_loc}");
            if committed.show_externs {
                for script in info.external_scripts_for(idx, dep_idx, dep_loc) {
                    if committed.show_types {
                        let _ = write!(rep.stdout(), "\t\t{script}\t");
                        for ty in info.types_of(idx, &script) {
                            let label = if ty == "\0null" { "null" } else { &ty };
                            let _ = write!(rep.stdout(), "{label} ");
                        }
                        let _ = writeln!(rep.stdout());
                    } else {
                        let _ = writeln!(rep.stdout(), "\t\t{script}");
                    }
                }
            }
        }
    }
    ExitCode::Success
}

fn has_typeless_external(group: &[swc_load::LoadedSwc]) -> bool {
    for swc in group {
        let mut defs: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for lib in &swc.libraries {
            for script in &lib.scripts {
                for d in &script.defs {
                    defs.insert(d.as_str());
                }
            }
        }
        for lib in &swc.libraries {
            for script in &lib.scripts {
                for (ty, dep) in &script.deps {
                    if ty.is_none() && !defs.contains(dep.as_str()) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Program name used in the help suffix (the Java
/// `PROGRAM_NAME`).
#[must_use]
pub const fn program_name() -> &'static str {
    PROGRAM
}
