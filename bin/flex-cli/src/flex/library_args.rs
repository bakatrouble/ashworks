//! `ashworks library` setting definitions: the modern
//! compc front end's covered flag set, defined once here on
//! `#[derive(FlexConfig)]` and flattened into
//! [`super::args::LibraryArgs`] beside the shared
//! `flex_config::defs` groups. The set mirrors `compc`'s own
//! covered variables (`crates/flex-compiler/src/compc/config_args`):
//! include roots, library/source paths, directory/size-report/
//! compute-digest output controls, and the compc toggles. Flags
//! `compc` does not define (mxmlc movie defaults, RSL bindings,
//! themes, defines, frames) are not exposed here — clap rejects
//! them on `ashworks library` rather than translating to a compc
//! unknown-variable error.
//!
//! Each field mirrors the compc field's spelling and shape;
//! translation to the compc argv lives in
//! [`super::translate`]. Doc comments carry no trailing period
//! (the `config_args` precedent).

use flex_config_derive::FlexConfig;

/// `ashworks library` invocation remainder (`--load-config`).
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct LibraryInvocation {
    /// Config file over defaults (repeatable). Naming a config this
    /// way replaces the default `${flexlib}/${configname}-config.xml`,
    /// exactly like `compc --load-config`
    #[flex(compat = "load-config", value_name = "filename")]
    pub load_config: Vec<String>,

    /// AIR mode (the `acompc` launcher variant): use the
    /// `air` config unless `--configname` is given explicitly
    #[flex(compat = "air")]
    pub air: bool,
}

/// `ashworks library` path lists: source/library/external paths,
/// locales and namespace mappings, mirroring `compc`'s
/// `LibraryPaths` group (the two library paths translate to the
/// pipeline's dotted canonical forms, the `--library-path`
/// precedent from `ashworks build`).
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct LibraryPaths {
    /// Source-path root (repeatable)
    #[flex(
        compat = "source-path",
        canonical = "compiler.source-path",
        value_name = "path"
    )]
    pub source_path: Vec<String>,

    /// Library SWC path (repeatable). Translated to the
    /// pipeline's `--compiler.library-path`
    #[flex(
        compat = "library-path",
        canonical = "compiler.library-path",
        value_name = "path"
    )]
    pub library_path: Vec<String>,

    /// Extern SWC library path (repeatable, type-check only).
    /// Translated to the pipeline's
    /// `--compiler.external-library-path`
    #[flex(
        compat = "external-library-path",
        canonical = "compiler.external-library-path",
        value_name = "path"
    )]
    pub external_library_path: Vec<String>,

    /// Locale (repeatable, comma-separated values are split by
    /// the pipeline as for `compc --locale`)
    #[flex(
        compat = "locale",
        canonical = "compiler.locale",
        value_name = "locale"
    )]
    pub locale: Vec<String>,

    /// Namespace-to-manifest mapping (repeatable `uri,manifest`),
    /// layered over the config `<namespaces>`
    #[flex(
        compat = "namespace",
        canonical = "compiler.namespaces.namespace",
        value_name = "uri,manifest"
    )]
    pub namespace: Vec<String>,
}

/// `ashworks library` include roots (mirrors `compc`'s `Include`
/// group): classes, sources, namespaces, resource bundles and
/// extra files, plus SWCs to force-load (`include-libraries`,
/// translated to `--compiler.include-libraries`).
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct LibraryIncludes {
    /// Classes to include (repeatable, comma-separated)
    #[flex(compat = "include-classes", value_name = "class")]
    pub include_classes: Vec<String>,

    /// Source directories to include (repeatable)
    #[flex(compat = "include-sources", value_name = "path")]
    pub include_sources: Vec<String>,

    /// Namespace URIs to include (repeatable)
    #[flex(compat = "include-namespaces", value_name = "uri")]
    pub include_namespaces: Vec<String>,

    /// Resource bundles to include (repeatable, comma-separated)
    #[flex(compat = "include-resource-bundles", value_name = "bundle")]
    pub include_resource_bundles: Vec<String>,

    /// Extra files to embed (repeatable `name,path` pairs, kept raw)
    #[flex(compat = "include-file", value_name = "name,path")]
    pub include_files: Vec<String>,

    /// SWC to force-load into the output (repeatable, translated
    /// to the pipeline's `--compiler.include-libraries`)
    #[flex(
        compat = "include-libraries",
        canonical = "compiler.include-libraries",
        value_name = "library"
    )]
    pub include_libraries: Vec<String>,
}

/// `ashworks library` output remainder: directory mode, size/link
/// reports and the structured-diagnostics destination (mirrors
/// `compc`'s `OutputRemainder` plus its `--diagnostics-output`).
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct LibraryOutput {
    /// Write an SWC directory instead of an archive
    /// (`--directory[=true|false]`)
    #[flex(compat = "directory", value_name = "bool")]
    pub directory: Option<bool>,

    /// Size report destination
    #[flex(compat = "size-report", value_name = "filename")]
    pub size_report: Option<String>,

    /// Link report destination
    #[flex(compat = "link-report", value_name = "filename")]
    pub link_report: Option<String>,

    /// Structured diagnostics file (default stdout; json/sarif only)
    #[flex(compat = "diagnostics-output", value_name = "filename")]
    pub diagnostics_output: Option<String>,
}

/// `ashworks library` toggles and driver knobs (mirrors `compc`'s
/// `Toggles` group): compute-digest, debug/strict,
/// omit-trace-statements, allow-source-path-overlap,
/// kept AS3 metadata, verbose-stacktraces, benchmark traces,
/// `--jobs`, the incremental cache, and the port-only
/// `--check` mode.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct LibraryToggles {
    /// Compute catalog digests (`--compute-digest[=true|false]`,
    /// default true)
    #[flex(compat = "compute-digest", value_name = "bool")]
    pub compute_digest: Option<bool>,

    /// Generate debuggable SWCs (`--debug[=true|false]`)
    #[flex(compat = "debug", canonical = "compiler.debug", value_name = "bool")]
    pub debug: Option<bool>,

    /// AS3 strict error checking (`--strict[=true|false]`)
    #[flex(compat = "strict", canonical = "compiler.strict", value_name = "bool")]
    pub strict: Option<bool>,

    /// Omit trace statements (`--omit-trace-statements[=true|false]`,
    /// default true)
    #[flex(
        compat = "omit-trace-statements",
        canonical = "compiler.omit-trace-statements",
        value_name = "bool"
    )]
    pub omit_trace_statements: Option<bool>,

    /// Allow overlapping source-path entries
    /// (`--allow-source-path-overlap[=true|false]`; translated to
    /// the pipeline's dotted `--compiler.allow-source-path-overlap`)
    #[flex(
        compat = "allow-source-path-overlap",
        canonical = "compiler.allow-source-path-overlap",
        value_name = "bool"
    )]
    pub allow_source_path_overlap: Option<bool>,

    /// Extra AS3 metadata to keep (repeatable; translated to the
    /// pipeline's `--compiler.keep-as3-metadata`)
    #[flex(
        compat = "keep-as3-metadata",
        canonical = "compiler.keep-as3-metadata",
        value_name = "name"
    )]
    pub keep_as3_metadata: Vec<String>,

    /// Verbose stacktraces (`--verbose-stacktraces[=true|false]`)
    #[flex(compat = "verbose-stacktraces", value_name = "bool")]
    pub verbose_stacktraces: Option<bool>,

    /// Print benchmark timings (`--benchmark[=true|false]`)
    #[flex(compat = "benchmark", value_name = "bool")]
    pub benchmark: Option<bool>,

    /// Compiler-detail benchmark level (`--benchmark-compiler-details <int>`,
    /// default 0)
    #[flex(compat = "benchmark-compiler-details", value_name = "int")]
    pub benchmark_compiler_details: Option<String>,

    /// Parallel worker count (`-j`/`--jobs[=<n>]`, port-only;
    /// absent = 1, bare = available parallelism)
    #[flex(
        compat = "jobs",
        short = 'j',
        value_name = "n",
        num_args = "0..=1",
        default_missing = "auto"
    )]
    pub jobs: Option<String>,

    /// Persistent per-unit cache directory (port-only
    /// `--incremental-cache-dir`; absent disables the cache)
    #[flex(compat = "incremental-cache-dir", value_name = "dir")]
    pub incremental_cache_dir: Option<String>,

    /// Check only (port-only): full diagnostics, no SWC or
    /// report writes (`--check[=true|false]`)
    #[flex(compat = "check", value_name = "bool")]
    pub check: Option<bool>,
}
