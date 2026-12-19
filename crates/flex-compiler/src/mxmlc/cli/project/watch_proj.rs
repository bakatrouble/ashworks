//! Project-mode `--watch` support (watch slice 3): recursive
//! argv hygiene and the watched set. The loop itself lives in
//! `maybe_run_project` over the shared `flex-compiler-core::watch`
//! engine; each iteration re-reads and re-parses the project file
//! and re-runs the ordinary per-target compiles, so project-file
//! edits (targets added/removed, options flipped) are honored by
//! the next rebuild.

use std::path::{Path, PathBuf};

use flex_compiler_core::watch::{WatchSpec, absolutize_lexical};

use super::{TargetConfig, parse_project_str};
use crate::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs;
use crate::mxmlc::cli::layer::token_context;

/// Remove every `--watch` flag (bare and `=value` forms) occurring
/// before `--`. Recursive per-target driver runs must not re-enter
/// single-target watch per target; the project loop owns watching.
pub(super) fn strip_watch_flag(normalized: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(normalized.len());
    let mut after_dashdash = false;
    for token in normalized {
        if after_dashdash {
            out.push(token.clone());
            continue;
        }
        if token == "--" {
            after_dashdash = true;
            out.push(token.clone());
            continue;
        }
        if token == "--watch" || token.starts_with("--watch=") {
            continue;
        }
        out.push(token.clone());
    }
    out
}

/// The watched set for one project watch generation: the project
/// file, the project tree, CLI `-source-path` entries (verbatim,
/// comma-split), the current targets' resolved source-paths and
/// mains (re-read from the project file at each refresh), and a
/// CLI file-spec when given.
pub(super) fn project_watch_spec(
    parsed: &MxmlcArgs,
    custom_tokens: &[(String, String)],
    project_path: &Path,
    project_dir: &Path,
    cwd: &Path,
) -> WatchSpec {
    let tokens = token_context(parsed, custom_tokens);
    let flexlib_abs = absolutize_lexical(cwd, Path::new(&tokens.flexlib));
    let project_abs = absolutize_lexical(cwd, project_dir);
    let initial = initial_targets(project_path, project_dir);
    let mut dirs: Vec<PathBuf> = Vec::new();
    push_unique(&mut dirs, project_dir.to_path_buf());
    for entry in parsed.paths.source_path_values() {
        for piece in entry.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                push_unique(&mut dirs, PathBuf::from(piece));
            }
        }
    }
    for target in &initial {
        for dir in &target.compiler.source_path {
            push_unique(&mut dirs, PathBuf::from(dir));
        }
    }
    dirs.retain(|dir| {
        let abs = absolutize_lexical(cwd, dir);
        abs == project_abs || !abs.starts_with(&flexlib_abs)
    });
    let mut files: Vec<PathBuf> = vec![project_path.to_path_buf()];
    for target in &initial {
        push_unique(&mut files, PathBuf::from(&target.main));
    }
    if let Some(spec) = parsed.file_specs.first() {
        push_unique(&mut files, PathBuf::from(spec));
    }
    let mut exclude_files: Vec<PathBuf> = Vec::new();
    if let Some(output) = &parsed.output.output {
        push_unique(&mut exclude_files, PathBuf::from(output));
    }
    if let Some(report) = &parsed.output_extras.link_report {
        push_unique(&mut exclude_files, (*report).clone());
    }
    for target in &initial {
        if let Some(output) = &target.output {
            push_unique(&mut exclude_files, PathBuf::from(output));
        }
        push_unique(
            &mut exclude_files,
            Path::new(&target.main).with_extension("swf"),
        );
    }
    if let Some(spec) = parsed.file_specs.first() {
        push_unique(&mut exclude_files, Path::new(spec).with_extension("swf"));
    }
    let mut exclude_dirs: Vec<PathBuf> = Vec::new();
    if let Some(cache) = &parsed.compiler.incremental_cache_dir {
        exclude_dirs.push(PathBuf::from(cache));
    }
    WatchSpec {
        dirs,
        files,
        exclude_files,
        exclude_dirs,
    }
}

/// Best-effort first parse for seeding the watched set; a missing
/// or invalid project file seeds nothing (iteration 1 reports the
/// error and the watched project path picks the file up on fix).
fn initial_targets(project_path: &Path, project_dir: &Path) -> Vec<TargetConfig> {
    let Ok(text) = std::fs::read_to_string(project_path) else {
        return Vec::new();
    };
    match parse_project_str(&text) {
        Ok(project) => project.resolved_targets(project_dir),
        Err(_) => Vec::new(),
    }
}

fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    if !path.as_os_str().is_empty() && !list.contains(&path) {
        list.push(path);
    }
}
