//! `ashworks library` translation: the modern compc front end's
//! parsed args become the exact argv the `compc` pipeline
//! (`ash_compiler::compc::run`) consumes, in canonical order. Split from
//! [`super::translate`] (the mxmlc-side translator) to keep both
//! files inside the layout gate; the emission rules are the
//! same general ones (every value flag `--flag=value`, one per
//! use, argv order kept, fixed canonical order). The two library
//! paths and include-libraries ride the pipeline's dotted
//! canonical forms; everything else forwards prefix-less.

use super::args::LibraryArgs;

fn push_bool(argv: &mut Vec<String>, name: &str, value: Option<bool>) {
    if let Some(value) = value {
        argv.push(format!("--{name}={value}"));
    }
}

fn push_list(argv: &mut Vec<String>, flag: &str, values: &[String]) {
    for value in values {
        argv.push(format!("--{flag}={value}"));
    }
}

/// Translate `ashworks library` into the `compc` pipeline argv.
pub(crate) fn library_argv(parsed: &LibraryArgs) -> Vec<String> {
    let mut argv = head_argv(parsed);
    push_head_toggles(&mut argv, parsed);
    push_paths(&mut argv, parsed);
    push_includes(&mut argv, parsed);
    push_output_and_toggles(&mut argv, parsed);
    argv
}

/// Load-config, flexlib/configname, output, target-player.
fn head_argv(parsed: &LibraryArgs) -> Vec<String> {
    let mut argv: Vec<String> = Vec::new();
    push_list(&mut argv, "load-config", &parsed.invocation.load_config);
    if let Some(flexlib) = &parsed.tokens.flexlib {
        argv.push(format!("--flexlib={flexlib}"));
    }
    let configname = parsed
        .tokens
        .configname
        .as_deref()
        .or_else(|| parsed.invocation.air.then_some("air"));
    if let Some(configname) = configname {
        argv.push(format!("--configname={configname}"));
    }
    if let Some(output) = &parsed.output.output {
        argv.push(format!("--output={output}"));
    }
    if let Some(version) = &parsed.target_player.target_player {
        argv.push(format!("--target-player={version}"));
    }
    argv
}

/// The head toggles (compute-digest, debug, strict, omit-trace,
/// allow-source-path-overlap as the dotted canonical).
fn push_head_toggles(argv: &mut Vec<String>, parsed: &LibraryArgs) {
    let toggles = &parsed.toggles;
    push_bool(argv, "compute-digest", toggles.compute_digest);
    push_bool(argv, "debug", toggles.debug);
    push_bool(argv, "strict", toggles.strict);
    push_bool(argv, "omit-trace-statements", toggles.omit_trace_statements);
    push_bool(
        argv,
        "compiler.allow-source-path-overlap",
        toggles.allow_source_path_overlap,
    );
}

/// Source-path, the two dotted library paths, locale, namespace.
fn push_paths(argv: &mut Vec<String>, parsed: &LibraryArgs) {
    let paths = &parsed.paths;
    push_list(argv, "source-path", &paths.source_path);
    push_list(argv, "compiler.library-path", &paths.library_path);
    push_list(
        argv,
        "compiler.external-library-path",
        &paths.external_library_path,
    );
    push_list(argv, "locale", &paths.locale);
    push_list(argv, "namespace", &paths.namespace);
}

/// The include roots (libraries ride the dotted canonical).
fn push_includes(argv: &mut Vec<String>, parsed: &LibraryArgs) {
    let includes = &parsed.includes;
    push_list(argv, "include-classes", &includes.include_classes);
    push_list(argv, "include-sources", &includes.include_sources);
    push_list(argv, "include-namespaces", &includes.include_namespaces);
    push_list(
        argv,
        "include-resource-bundles",
        &includes.include_resource_bundles,
    );
    push_list(argv, "include-file", &includes.include_files);
    push_list(
        argv,
        "compiler.include-libraries",
        &includes.include_libraries,
    );
}

/// Output remainder, trailing toggles, diagnostics and check.
fn push_output_and_toggles(argv: &mut Vec<String>, parsed: &LibraryArgs) {
    let remainder = &parsed.output_remainder;
    push_bool(argv, "directory", remainder.directory);
    if let Some(value) = &remainder.size_report {
        argv.push(format!("--size-report={value}"));
    }
    if let Some(value) = &remainder.link_report {
        argv.push(format!("--link-report={value}"));
    }
    let toggles = &parsed.toggles;
    push_list(
        argv,
        "compiler.keep-as3-metadata",
        &toggles.keep_as3_metadata,
    );
    push_bool(argv, "verbose-stacktraces", toggles.verbose_stacktraces);
    push_bool(argv, "benchmark", toggles.benchmark);
    if let Some(value) = &toggles.benchmark_compiler_details {
        argv.push(format!("--benchmark-compiler-details={value}"));
    }
    if let Some(value) = &toggles.jobs {
        argv.push(format!("--jobs={value}"));
    }
    if let Some(value) = &toggles.incremental_cache_dir {
        argv.push(format!("--incremental-cache-dir={value}"));
    }
    let format = parsed
        .diagnostics
        .diagnostics_format
        .as_deref()
        .or_else(|| parsed.json.then_some("json"));
    if let Some(format) = format {
        argv.push(format!("--diagnostics-format={format}"));
    }
    if let Some(value) = &remainder.diagnostics_output {
        argv.push(format!("--diagnostics-output={value}"));
    }
    push_bool(argv, "check", toggles.check);
}
