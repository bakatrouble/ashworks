//! Library targets -> `compc` argv (slice 2): the compc-supported
//! subset of the project flags plus output and the
//! `-include-classes` root, run in-process via `crate::compc::run`.

use std::collections::HashSet;
use std::path::Path;

use super::argv::compiler_argv;
use super::resolve::TargetConfig;

/// Flag names `compc` accepts (both spellings where it has aliases)
/// plus compc-only roots a user may pass. Mxmlc-only options (theme,
/// RSL bindings, defines, frames, movie defaults, dump-config, …)
/// are dropped for library compiles instead of failing compc's
/// parser (see `docs/workflow/toml-project.md`, Limitations).
const COMPC_FLAGS: &str = "load-config target-player debug compiler.debug strict \
    source-path compiler.source-path library-path compiler.library-path \
    external-library-path compiler.external-library-path locale compiler.locale \
    namespace compiler.namespaces.namespace include-libraries \
    compiler.include-libraries keep-as3-metadata compiler.keep-as3-metadata \
    jobs flexlib configname output link-report include-classes include-sources \
    include-namespaces include-resource-bundles include-file directory \
    size-report compute-digest benchmark verbose-stacktraces \
    diagnostics-format diagnostics-output incremental-cache-dir check";

fn compc_allowed(flag: &str) -> bool {
    COMPC_FLAGS.split_whitespace().any(|f| f == flag)
}

/// Flag name of a `--name[=value]` token.
fn flag_name(token: &str) -> Option<&str> {
    token
        .strip_prefix("--")
        .map(|rest| rest.split('=').next().unwrap_or(rest))
}

/// Filter the user's CLI base argv to what `compc` accepts. Allowed
/// `--flag value` separate forms keep their value; dropped flags'
/// values fall out as bare tokens and are dropped, as is everything
/// from `--` on (the target branch has no file-specs). Shorts `-o`/
/// `-j` reach compc; other shorts and `+token` words are dropped
/// (`+flexlib`/`+configname` arrive already normalized to `--flag=`).
fn compc_base_argv(base: &[String]) -> Vec<String> {
    let mut argv = Vec::new();
    let mut i = 0;
    while i < base.len() {
        let token = &base[i];
        if token == "--" {
            break;
        }
        if let Some(name) = flag_name(token) {
            if compc_allowed(name) {
                argv.push(token.clone());
                if !token.contains('=')
                    && let Some(value) = base
                        .get(i + 1)
                        .filter(|next| !next.starts_with('-') || next.as_str() == "-")
                {
                    argv.push(value.clone());
                    i += 1;
                }
            }
        } else if token.len() > 1 && token.starts_with('-') && !token.starts_with('+') {
            let short = token[1..].chars().next();
            if matches!(short, Some('o' | 'j')) {
                argv.push(token.clone());
                if token.len() == 2
                    && let Some(value) = base
                        .get(i + 1)
                        .filter(|next| !next.starts_with('-') || next.as_str() == "-")
                {
                    argv.push(value.clone());
                    i += 1;
                }
            }
        }
        i += 1;
    }
    argv
}

/// The compc root for a library target: when a source-path root
/// contains `main`, the class is the path relative to the longest
/// such root; otherwise the parent dir is added as a source-path
/// root and the class is the file stem.
fn library_root(target: &TargetConfig) -> (String, Option<String>) {
    let main = Path::new(&target.main);
    let best = target
        .compiler
        .source_path
        .iter()
        .filter(|root| !root.is_empty() && !root.contains('{') && main.starts_with(root))
        .max_by_key(|root| Path::new(root).components().count());
    if let Some(root) = best
        && let Ok(rel) = main.strip_prefix(root)
    {
        let parts: Vec<String> = rel
            .with_extension("")
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .filter(|part| !part.is_empty())
            .collect();
        if !parts.is_empty() {
            return (parts.join("."), None);
        }
    }
    let class = main
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    let source = main
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.to_string_lossy().into_owned());
    (class, source)
}

/// Full `compc` argv for `target` on its own (no CLI base).
#[must_use]
pub fn compc_argv(target: &TargetConfig) -> Vec<String> {
    compc_argv_for_target(target, &HashSet::new(), &[])
}

/// Like [`compc_argv`] but dropping scalar keys already set in
/// `explicit` (CLI beats project) and appending the compc-filtered
/// user CLI `base`. An explicit CLI `--output`/`-o` in `base`
/// replaces the project/derived output, which compc requires.
pub(crate) fn compc_argv_for_target(
    target: &TargetConfig,
    explicit: &HashSet<String>,
    base: &[String],
) -> Vec<String> {
    let mut argv: Vec<String> = compiler_argv(&target.compiler, explicit)
        .into_iter()
        .filter(|token| flag_name(token).is_some_and(compc_allowed))
        .collect();
    if !explicit.contains("flexlib")
        && let Some(flexlib) = &target.flexlib
    {
        argv.push(format!("--flexlib={flexlib}"));
    }
    if !explicit.contains("output") {
        let output = target.output.clone().unwrap_or_else(|| {
            Path::new(&target.main)
                .with_extension("swc")
                .to_string_lossy()
                .into_owned()
        });
        argv.push(format!("--output={output}"));
    }
    argv.extend(compc_base_argv(base));
    let (class, add_source) = library_root(target);
    if let Some(source) = add_source {
        argv.push(format!("--source-path={source}"));
    }
    argv.push(format!("--include-classes={class}"));
    argv
}
