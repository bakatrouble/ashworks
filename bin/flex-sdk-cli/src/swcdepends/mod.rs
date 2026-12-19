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

use std::collections::HashSet;

use crate::swcdepends::config::{Buffer, ConfigError, peek_values};
use crate::swcdepends::help::{HELP_SUFFIX, START_MESSAGE, VERSION_LINE};

const PROGRAM: &str = "swcdepends";

/// Run the tool over `args` (without argv[0]); returns the
/// exit code (`ThreadLocalToolkit.errorCount()` in Java).
pub fn run(args: &[String], out: &mut dyn std::fmt::Write, err: &mut dyn std::fmt::Write) -> i32 {
    let mut buf = Buffer::with_defaults();
    // First CLI parse (peek for flexlib/load-config/version/help).
    if let Err(e) = buf.parse_cli(args) {
        return parse_error_exit(&e, err);
    }
    // flexlib token: buffer token (launcher `+flexlib=...` or a
    // `-Dflexlib` system property), else $FLEX_HOME/frameworks
    // (the launcher injection), else ".".
    if !buf.has_token("flexlib") {
        let flexlib = match std::env::var("FLEX_HOME") {
            Ok(home) if !home.is_empty() => format!("{home}/frameworks"),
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
        let _ = write!(out, "{VERSION_LINE}");
        return 0;
    }
    if buf.has_var("help") {
        let keywords = help_keywords(&buf);
        let _ = write!(out, "{START_MESSAGE}\n\n{}", help::usage(&keywords));
        let _ = writeln!(out);
        return 0;
    }

    // Load -load-config files (defaults + CLI peek values).
    let configs = match peek_values(&buf, "load-config") {
        Ok(v) => v.unwrap_or_default(),
        Err(e) => return config_error_exit(&e, err),
    };
    for cv in &configs {
        for path in &cv.args {
            match validate::load_config_arg(&mut buf, path, cv, out) {
                Ok(()) => {}
                Err(e) => return config_error_exit(&e, err),
            }
        }
    }

    // Project file: <target>-config.xml beside the last
    // -file-specs value, if it resolves.
    if let Some(project) = validate::project_config_path(&buf)
        && let Ok(Some((text, canonical, parent))) = validate::read_resolved(&project, None)
        && let Err(e) =
            config::load_config_file(&mut buf, &text, &canonical, parent.as_deref(), out)
    {
        return config_error_exit(&e, err);
    }

    // Command line re-parsed on top of files/defaults.
    buf.clear_source_vars("command line");
    if let Err(e) = buf.parse_cli(args) {
        return parse_error_exit(&e, err);
    }

    let committed = match config::commit_buffer(&buf) {
        Ok(c) => c,
        Err(e) => return config_error_exit(&e, err),
    };

    // ToolsConfiguration.validate + target check.
    match validate::validate(&buf, &committed, out, err) {
        Ok(()) => {}
        Err(e) => return config_error_exit(&e, err),
    }

    run_dump(&committed, out, err)
}

fn parse_error_exit(e: &config::ParseError, err: &mut dyn std::fmt::Write) -> i32 {
    match e {
        config::ParseError::Config(ce) => config_error_exit(ce, err),
        config::ParseError::Npe => {
            let _ = writeln!(err, "Error: {}", config::NPE_MESSAGE);
            let _ = writeln!(err);
            1
        }
    }
}

/// `Mxmlc.processConfigurationException`: the logger line
/// (`{source}({line}): Error: {msg}` + excerpt for file
/// sources, blank-line terminated) plus the help suffix for
/// command-line / source-less errors.
fn config_error_exit(e: &ConfigError, err: &mut dyn std::fmt::Write) -> i32 {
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
    let _ = writeln!(err, "{line}");
    let _ = writeln!(err);
    if e.wants_help_suffix() {
        let _ = write!(err, "{HELP_SUFFIX}");
    }
    1
}

/// `Mxmlc.processHelp` keyword collection: dash-stripped help
/// values into a set; the empty set becomes `{"help"}`.
fn help_keywords(buf: &Buffer) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut keywords: Vec<String> = Vec::new();
    if let Some(vals) = buf.var_values("help") {
        for v in vals {
            for arg in &v.args {
                let stripped = arg.trim_start_matches('-').to_string();
                if seen.insert(stripped.clone()) {
                    keywords.push(stripped);
                }
            }
        }
    }
    if keywords.is_empty() {
        keywords.push("help".to_string());
    }
    keywords
}

fn run_dump(
    committed: &config::Committed,
    out: &mut dyn std::fmt::Write,
    err: &mut dyn std::fmt::Write,
) -> i32 {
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

    let group = match swc_load::load_group(&paths, committed.warnings, err) {
        Ok(g) => g,
        Err(swc_load::LoadFailure::Logged) => return 1,
        Err(swc_load::LoadFailure::Silent) => return 0,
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
        let _ = writeln!(err, "Error: null");
        let _ = writeln!(err);
        return 1;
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
        let _ = writeln!(out, "{loc}:");
        for dep_idx in info.dependencies_of(idx) {
            let dep_loc = &group[dep_idx].location;
            let _ = writeln!(out, "\t{dep_loc}");
            if committed.show_externs {
                for script in info.external_scripts_for(idx, dep_idx, dep_loc) {
                    if committed.show_types {
                        let _ = write!(out, "\t\t{script}\t");
                        for ty in info.types_of(idx, &script) {
                            let label = if ty == "\0null" { "null" } else { &ty };
                            let _ = write!(out, "{label} ");
                        }
                        let _ = writeln!(out);
                    } else {
                        let _ = writeln!(out, "\t\t{script}");
                    }
                }
            }
        }
    }
    0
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
