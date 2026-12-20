//! Translating a resolved target into `mxmlc` argv: the
//! conversion the multi-output path builds on. Every project
//! option becomes the exact
//! CLI flag an equivalent flag invocation would pass (`--flag=value`
//! form, so list flags never trip the reference `AmbiguousParse` rule),
//! and compilation then goes through the ordinary driver (`cli::run`).

use std::collections::HashSet;

use super::resolve::TargetConfig;
use super::types::CompilerOptions;

/// Scalar (single-set) keys: when the real command line sets one of
/// these, the project value for it is dropped (CLI beats project).
const SCALAR_KEYS: &[&str] = &[
    "output",
    "target-player",
    "swf-version",
    "debug",
    "optimize",
    "strict",
    "allow-source-path-overlap",
    "accessible",
    "use-network",
    "warnings",
    "show-actionscript-warnings",
    "show-binding-warnings",
    "show-deprecation-warnings",
    "keep-generated-actionscript",
    "static-link-runtime-shared-libraries",
    "default-size",
    "default-background-color",
    "default-frame-rate",
    "default-script-limits",
    "benchmark",
    "benchmark-compiler-details",
    "jobs",
    "flexlib",
];

/// Canonical scalar key for a `--flag` name (both the prefix-less and
/// the `compiler.`-dotted spellings map to the same key).
fn canonical_key(flag: &str) -> Option<&'static str> {
    let bare = flag.strip_prefix("compiler.").unwrap_or(flag);
    let key = match bare {
        "keep" => "keep-generated-actionscript",
        other => other,
    };
    SCALAR_KEYS
        .iter()
        .copied()
        .find(|candidate| *candidate == key)
}

/// The set of scalar config keys explicitly present in the normalized
/// argv (tokens before `--`). List-valued keys are not recorded: they
/// concatenate across layers instead of overriding.
pub(crate) fn explicit_scalars(normalized: &[String]) -> HashSet<String> {
    let mut explicit = HashSet::new();
    for token in normalized {
        if token == "--" {
            break;
        }
        if let Some(rest) = token.strip_prefix("--") {
            let name = rest.split('=').next().unwrap_or(rest);
            if let Some(key) = canonical_key(name) {
                explicit.insert(key.to_string());
            }
        } else if token.len() > 1 && token.starts_with('-') && !token.starts_with("--") {
            // Single-dash spellings were normalized away except shorts.
            if token[1..].starts_with('o') {
                explicit.insert("output".to_string());
            } else if token[1..].starts_with('j') {
                explicit.insert("jobs".to_string());
            }
        }
    }
    explicit
}

fn push_list(argv: &mut Vec<String>, flag: &str, values: &[String]) {
    for value in values {
        argv.push(format!("--{flag}={value}"));
    }
}

fn push_bool(
    argv: &mut Vec<String>,
    flag: &str,
    value: Option<bool>,
    explicit: &HashSet<String>,
    key: &str,
) {
    if explicit.contains(key) {
        return;
    }
    if let Some(value) = value {
        argv.push(format!("--{flag}={value}"));
    }
}

fn push_scalar(
    argv: &mut Vec<String>,
    flag: &str,
    value: Option<&str>,
    explicit: &HashSet<String>,
    key: &str,
) {
    if explicit.contains(key) {
        return;
    }
    if let Some(value) = value {
        argv.push(format!("--{flag}={value}"));
    }
}

/// Push a two-int pair flag (`--flag=a,b`) unless explicitly set.
fn push_pair(
    argv: &mut Vec<String>,
    flag: &str,
    values: Option<&[i64]>,
    explicit: &HashSet<String>,
    key: &str,
) {
    if explicit.contains(key) {
        return;
    }
    if let Some(values) = values
        && values.len() == 2
    {
        argv.push(format!("--{flag}={},{}", values[0], values[1]));
    }
}

/// Compiler flags for `opts`, skipping scalar keys in `explicit` (set on
/// the real command line). List fields always pass through, in schema
/// order, so project values merge ahead of CLI values like Java's
/// list-merge (`CompilerConfiguration.java:115-125`).
fn scalar_head_argv(opts: &CompilerOptions, explicit: &HashSet<String>) -> Vec<String> {
    let mut argv = Vec::new();
    push_list(&mut argv, "load-config", &opts.load_config);
    push_scalar(
        &mut argv,
        "target-player",
        opts.target_player.as_deref(),
        explicit,
        "target-player",
    );
    push_scalar(
        &mut argv,
        "swf-version",
        opts.swf_version.map(|q| q.to_string()).as_deref(),
        explicit,
        "swf-version",
    );
    push_bool(&mut argv, "debug", opts.debug, explicit, "debug");
    push_bool(&mut argv, "optimize", opts.optimize, explicit, "optimize");
    push_bool(&mut argv, "strict", opts.strict, explicit, "strict");
    push_bool(
        &mut argv,
        "allow-source-path-overlap",
        opts.allow_source_path_overlap,
        explicit,
        "allow-source-path-overlap",
    );
    push_bool(
        &mut argv,
        "accessible",
        opts.accessible,
        explicit,
        "accessible",
    );
    push_bool(
        &mut argv,
        "use-network",
        opts.use_network,
        explicit,
        "use-network",
    );
    push_bool(&mut argv, "warnings", opts.warnings, explicit, "warnings");
    push_bool(
        &mut argv,
        "show-actionscript-warnings",
        opts.show_actionscript_warnings,
        explicit,
        "show-actionscript-warnings",
    );
    push_bool(
        &mut argv,
        "show-binding-warnings",
        opts.show_binding_warnings,
        explicit,
        "show-binding-warnings",
    );
    push_bool(
        &mut argv,
        "show-deprecation-warnings",
        opts.show_deprecation_warnings,
        explicit,
        "show-deprecation-warnings",
    );
    push_bool(
        &mut argv,
        "keep-generated-actionscript",
        opts.keep_generated_actionscript,
        explicit,
        "keep-generated-actionscript",
    );
    push_bool(
        &mut argv,
        "static-link-runtime-shared-libraries",
        opts.static_link_runtime_shared_libraries,
        explicit,
        "static-link-runtime-shared-libraries",
    );
    argv.extend(scalar_tail_argv(opts, explicit));
    argv
}

/// Movie-default and `jobs` scalars (tail of [`scalar_head_argv`],
/// split for the line cap; order is the emitted argv order).
fn scalar_tail_argv(opts: &CompilerOptions, explicit: &HashSet<String>) -> Vec<String> {
    let mut argv = Vec::new();
    push_pair(
        &mut argv,
        "default-size",
        opts.default_size.as_deref(),
        explicit,
        "default-size",
    );
    push_scalar(
        &mut argv,
        "default-background-color",
        opts.default_background_color
            .map(|q| q.to_string())
            .as_deref(),
        explicit,
        "default-background-color",
    );
    push_scalar(
        &mut argv,
        "default-frame-rate",
        opts.default_frame_rate.map(|q| q.to_string()).as_deref(),
        explicit,
        "default-frame-rate",
    );
    push_pair(
        &mut argv,
        "default-script-limits",
        opts.default_script_limits.as_deref(),
        explicit,
        "default-script-limits",
    );
    push_bool(
        &mut argv,
        "benchmark",
        opts.benchmark,
        explicit,
        "benchmark",
    );
    push_scalar(
        &mut argv,
        "benchmark-compiler-details",
        opts.benchmark_compiler_details
            .map(|q| q.to_string())
            .as_deref(),
        explicit,
        "benchmark-compiler-details",
    );
    push_scalar(&mut argv, "jobs", opts.jobs.as_deref(), explicit, "jobs");
    argv
}

fn list_argv(opts: &CompilerOptions) -> Vec<String> {
    let mut argv = Vec::new();
    push_list(&mut argv, "source-path", &opts.source_path);
    push_list(&mut argv, "compiler.library-path", &opts.library_path);
    push_list(
        &mut argv,
        "compiler.external-library-path",
        &opts.external_library_path,
    );
    push_list(&mut argv, "locale", &opts.locale);
    push_list(&mut argv, "theme", &opts.theme);
    push_list(&mut argv, "namespace", &opts.namespace);
    push_list(
        &mut argv,
        "runtime-shared-library-path",
        &opts.runtime_shared_library_path,
    );
    push_list(
        &mut argv,
        "runtime-shared-libraries",
        &opts.runtime_shared_libraries,
    );
    push_list(
        &mut argv,
        "compiler.include-libraries",
        &opts.include_libraries,
    );
    push_list(&mut argv, "compiler.define", &opts.defines);
    push_list(&mut argv, "externs", &opts.externs);
    push_list(&mut argv, "includes", &opts.includes);
    push_list(
        &mut argv,
        "compiler.keep-as3-metadata",
        &opts.keep_as3_metadata,
    );
    for frame in &opts.frames {
        let mut value = frame.label.clone();
        for class in &frame.classes {
            value.push(',');
            value.push_str(class);
        }
        argv.push(format!("--frames.frame={value}"));
    }
    argv
}

/// `compiler_argv` is the head (load-config + scalars) followed by the
/// list flags, in that deterministic order.
pub(crate) fn compiler_argv(opts: &CompilerOptions, explicit: &HashSet<String>) -> Vec<String> {
    let mut argv = scalar_head_argv(opts, explicit);
    argv.extend(list_argv(opts));
    argv
}

/// Full argv for compiling `target` on its own (no CLI base): project
/// flags, `--output` when set, and the main source last. This is the
/// conversion the multi-output path consumes per target; the
/// project
/// runner interleaves the user's own flags via [`argv_for_target`].
#[must_use]
pub fn compile_one_argv(target: &TargetConfig) -> Vec<String> {
    argv_for_target(target, &HashSet::new(), true)
}

/// Like [`compile_one_argv`] but dropping scalar keys already set in
/// `explicit` (CLI beats project), optionally leaving the main source
/// to the caller (the CLI file-spec branch keeps the user's token).
pub(crate) fn argv_for_target(
    target: &TargetConfig,
    explicit: &HashSet<String>,
    include_main: bool,
) -> Vec<String> {
    let mut argv = compiler_argv(&target.compiler, explicit);
    push_scalar(
        &mut argv,
        "flexlib",
        target.flexlib.as_deref(),
        explicit,
        "flexlib",
    );
    push_scalar(
        &mut argv,
        "output",
        target.output.as_deref(),
        explicit,
        "output",
    );
    if include_main {
        argv.push(target.main.clone());
    }
    argv
}
