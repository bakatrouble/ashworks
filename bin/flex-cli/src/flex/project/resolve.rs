//! Resolving a parsed `flex.toml` into per-target configs:
//! `[compiler]` merged under each target, paths resolved against
//! the project file's directory. The rules mirror the pipeline
//! project's resolution (`crates/flex-compiler/src/mxmlc/cli/project/
//! resolve.rs`, `docs/workflow/toml-project.md` "Path resolution"
//! and "Precedence") so a file means the same thing under `flex`
//! and under `mxmlc --project`; only the flex-only keys
//! (`link-report`, `diagnostics-output` among path values) resolve
//! additionally here.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use super::types::{CompilerOptions, ProjectFile, TargetKind};

/// One resolved target: `[compiler]` merged under the target's
/// own `compiler`, with path fields resolved against the project
/// directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTarget {
    /// Target name, when given.
    pub name: Option<String>,
    /// Target kind.
    pub kind: TargetKind,
    /// Main source path (resolved against the project directory).
    pub main: String,
    /// Output path (resolved), when given.
    pub output: Option<String>,
    /// Frameworks directory from `[project] flexlib` (resolved).
    pub flexlib: Option<String>,
    /// Config name from `[project] configname` (flex-only key).
    pub configname: Option<String>,
    /// Effective compiler options for this target.
    pub compiler: CompilerOptions,
}

/// Resolve one path-bearing value against `base_dir`: absolute
/// values and values containing `{...}` token placeholders
/// (`{locale}`, `${flexlib}`, `{playerglobalHome}`, …) pass
/// through verbatim for the driver's own token expansion;
/// everything else is joined.
pub(crate) fn resolve_path(base_dir: &Path, value: &str) -> String {
    if value.contains('{') || Path::new(value).is_absolute() {
        return value.to_string();
    }
    base_dir.join(value).to_string_lossy().into_owned()
}

/// Lexically absolutize `path` against `base` and normalize
/// `.`/`..` components without touching the filesystem (mirrors
/// the pipeline project's helper).
pub(crate) fn absolutize_lexical(base: &Path, path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::RootDir => out.push(Component::RootDir),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(part) => out.push(part),
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
        }
    }
    out
}

fn resolve_paths(base_dir: &Path, opts: &CompilerOptions) -> CompilerOptions {
    let mut resolved = opts.clone();
    let resolve_list = |values: &mut Vec<String>| {
        for value in values.iter_mut() {
            *value = resolve_path(base_dir, value);
        }
    };
    resolve_list(&mut resolved.source_path);
    resolve_list(&mut resolved.library_path);
    resolve_list(&mut resolved.external_library_path);
    resolve_list(&mut resolved.theme);
    resolve_list(&mut resolved.load_config);
    resolve_list(&mut resolved.include_libraries);
    if let Some(value) = &resolved.resource_bundle_list {
        resolved.resource_bundle_list = Some(resolve_path(base_dir, value));
    }
    if let Some(value) = &resolved.link_report {
        resolved.link_report = Some(resolve_path(base_dir, value));
    }
    if let Some(value) = &resolved.diagnostics_output {
        resolved.diagnostics_output = Some(resolve_path(base_dir, value));
    }
    resolved
}

/// `[compiler]` merged under a target's own table: lists
/// concatenate defaults-first, scalars take the target's value
/// when set (the pipeline project's merge rule).
fn merge_compiler(defaults: &CompilerOptions, own: &CompilerOptions) -> CompilerOptions {
    let mut merged = defaults.clone();
    merged.source_path.extend(own.source_path.iter().cloned());
    merged.library_path.extend(own.library_path.iter().cloned());
    merged
        .external_library_path
        .extend(own.external_library_path.iter().cloned());
    merged.locale.extend(own.locale.iter().cloned());
    merged.theme.extend(own.theme.iter().cloned());
    merged.namespace.extend(own.namespace.iter().cloned());
    merged.load_config.extend(own.load_config.iter().cloned());
    merged
        .include_libraries
        .extend(own.include_libraries.iter().cloned());
    merged
        .include_resource_bundles
        .extend(own.include_resource_bundles.iter().cloned());
    merged
        .runtime_shared_library_path
        .extend(own.runtime_shared_library_path.iter().cloned());
    merged
        .runtime_shared_libraries
        .extend(own.runtime_shared_libraries.iter().cloned());
    merged.rsl_domain.extend(own.rsl_domain.iter().cloned());
    merged.defines.extend(own.defines.iter().cloned());
    merged.externs.extend(own.externs.iter().cloned());
    merged.includes.extend(own.includes.iter().cloned());
    merged
        .keep_as3_metadata
        .extend(own.keep_as3_metadata.iter().cloned());
    merged.frames.extend(own.frames.iter().cloned());
    merged.target_player = own
        .target_player
        .clone()
        .or_else(|| merged.target_player.clone());
    merged.swf_version = own.swf_version.or(merged.swf_version);
    merged.debug = own.debug.or(merged.debug);
    merged.optimize = own.optimize.or(merged.optimize);
    merged.strict = own.strict.or(merged.strict);
    merged.accessible = own.accessible.or(merged.accessible);
    merged.use_network = own.use_network.or(merged.use_network);
    merged.warnings = own.warnings.or(merged.warnings);
    merged.show_actionscript_warnings = own
        .show_actionscript_warnings
        .or(merged.show_actionscript_warnings);
    merged.show_binding_warnings = own.show_binding_warnings.or(merged.show_binding_warnings);
    merged.show_deprecation_warnings = own
        .show_deprecation_warnings
        .or(merged.show_deprecation_warnings);
    merged.keep_generated_actionscript = own
        .keep_generated_actionscript
        .or(merged.keep_generated_actionscript);
    merged.static_link_runtime_shared_libraries = own
        .static_link_runtime_shared_libraries
        .or(merged.static_link_runtime_shared_libraries);
    merged.include_inheritance_dependencies_only = own
        .include_inheritance_dependencies_only
        .or(merged.include_inheritance_dependencies_only);
    merged.benchmark = own.benchmark.or(merged.benchmark);
    merged.resource_bundle_list = own
        .resource_bundle_list
        .clone()
        .or_else(|| merged.resource_bundle_list.clone());
    merged.default_size = own
        .default_size
        .clone()
        .or_else(|| merged.default_size.clone());
    merged.default_background_color = own
        .default_background_color
        .or(merged.default_background_color);
    merged.default_frame_rate = own.default_frame_rate.or(merged.default_frame_rate);
    merged.default_script_limits = own
        .default_script_limits
        .clone()
        .or_else(|| merged.default_script_limits.clone());
    merged.jobs = own.jobs.clone().or_else(|| merged.jobs.clone());
    merged.link_report = own
        .link_report
        .clone()
        .or_else(|| merged.link_report.clone());
    merged.diagnostics_format = own
        .diagnostics_format
        .clone()
        .or_else(|| merged.diagnostics_format.clone());
    merged.diagnostics_output = own
        .diagnostics_output
        .clone()
        .or_else(|| merged.diagnostics_output.clone());
    merged
}

/// Filter resolved targets by `--target <name>` selections (file
/// order preserved). Empty selection keeps every target.
/// Duplicate CLI names and unknown names are errors before any
/// compile; only named targets can be selected.
pub(crate) fn apply_selection(
    targets: Vec<ResolvedTarget>,
    selection: &[String],
) -> Result<Vec<ResolvedTarget>, String> {
    if selection.is_empty() {
        return Ok(targets);
    }
    let mut seen = HashSet::new();
    for name in selection {
        if name.trim().is_empty() {
            return Err("--target requires a non-empty target name".to_string());
        }
        if !seen.insert(name.as_str()) {
            return Err(format!("duplicate --target '{name}'"));
        }
        if !targets
            .iter()
            .any(|t| t.name.as_deref() == Some(name.as_str()))
        {
            let available: Vec<&str> = targets.iter().filter_map(|t| t.name.as_deref()).collect();
            let list = if available.is_empty() {
                "none".to_string()
            } else {
                available.join(", ")
            };
            return Err(format!(
                "unknown target '{name}' (available targets: {list})"
            ));
        }
    }
    Ok(targets
        .into_iter()
        .filter(|t| t.name.as_deref().is_some_and(|n| seen.contains(n)))
        .collect())
}

impl ProjectFile {
    /// `[compiler]` defaults with paths resolved against
    /// `base_dir` (used when a CLI file-spec supplies the target
    /// and matches no `[[target]]`).
    #[must_use]
    pub fn resolved_defaults(&self, base_dir: &Path) -> CompilerOptions {
        resolve_paths(base_dir, &self.compiler)
    }

    /// Every `[[target]]` with `[compiler]` merged underneath and
    /// paths resolved against `base_dir` (the project file's
    /// directory), in file order.
    #[must_use]
    pub fn resolved_targets(&self, base_dir: &Path) -> Vec<ResolvedTarget> {
        let defaults = resolve_paths(base_dir, &self.compiler);
        let flexlib = self
            .project
            .flexlib
            .as_deref()
            .map(|v| resolve_path(base_dir, v));
        let configname = self.project.configname.clone();
        self.targets
            .iter()
            .map(|target| {
                let own = resolve_paths(base_dir, &target.compiler);
                ResolvedTarget {
                    name: target.name.clone(),
                    kind: target.kind,
                    main: resolve_path(base_dir, &target.main),
                    output: target.output.as_deref().map(|o| resolve_path(base_dir, o)),
                    flexlib: flexlib.clone(),
                    configname: configname.clone(),
                    compiler: merge_compiler(&defaults, &own),
                }
            })
            .collect()
    }
}
