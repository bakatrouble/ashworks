//! `clap` derive surface for `asdoc`: single-dash Java spellings are
//! rewritten first (shared `flex_config::normalize`, as in
//! `compc-cli`), then parsed into [`ClapArgs`]; the caller maps
//! failures back to the reference-shaped error line.
//!
//! Covered variable set: the `ASDocConfiguration` own variables
//! plus the inherited compiler/tool variables the pipeline reads
//! (`compiler.source-path`, `compiler.library-path`,
//! `compiler.external-library-path`, `warnings`, `lenient`,
//! `flexlib`/`configname` tokens, `load-config`). Boolean flags
//! use `require_equals` (a boolean never consumes a
//! space-separated value, `CommandLineConfigurator.java:219-223` —
//! the `isBoolean` short-circuit at `:213-219`).

use clap::Parser;

use crate::asdoc::args::{AsdocArgs, push_list, push_path_list};

/// Long flags the Java launcher spells with one dash (covered set +
/// accepted-and-ignored set). Single-char alphas stay clap shorts.
const JAVA_LONG_FLAGS: &[&str] = &[
    "version",
    "help",
    "load-config",
    "flexlib",
    "configname",
    "doc-sources",
    "doc-classes",
    "doc-namespaces",
    "output",
    "main-title",
    "window-title",
    "footer",
    "exclude-classes",
    "exclude-sources",
    "exclude-dependencies",
    "keep-xml",
    "skip-xsl",
    "lenient",
    "warnings",
    "templates-path",
    "examples-path",
    "package-description-file",
    "left-frameset-width",
    "source-path",
    "compiler.source-path",
    "namespace",
    "compiler.namespaces.namespace",
    "compiler.library-path",
    "library-path",
    "compiler.external-library-path",
    "external-library-path",
    "compiler.doc",
    "date-in-footer",
    "include-lookup-only",
    "restore-builtin-classes",
    "include-all-for-asdoc",
    "packages.package",
];

pub(crate) fn normalize_java_flags(args: &[String]) -> Vec<String> {
    flex_config::normalize::normalize_with_flags(args, JAVA_LONG_FLAGS)
}

/// `asdoc` command-line surface (covered subset), clap derive mirror
/// of [`AsdocArgs`]. Disabled built-in help/version: `-help`/`-version`
/// are reference triggers handled by the caller.
#[derive(Debug, Parser)]
#[allow(
    dead_code,
    reason = "templates-path/examples-path/package-description-file/left-frameset-width/load-config/flexlib/configname are covered-set inputs (validated/layered, template rendering deferred)"
)]
#[command(
    name = "asdoc",
    disable_version_flag = true,
    disable_help_flag = true,
    arg_required_else_help = false
)]
pub(crate) struct ClapArgs {
    /// Source directories/files (Java `-doc-sources`, alias `-ds`).
    #[arg(long = "doc-sources", alias = "ds", value_name = "path-element", num_args = 0..=1)]
    doc_sources: Vec<String>,

    /// Classes to document (Java `-doc-classes`, alias `-dc`).
    #[arg(long = "doc-classes", alias = "dc", value_name = "class", num_args = 0..=1)]
    doc_classes: Vec<String>,

    /// Namespaces to document (Java `-doc-namespaces`, alias `-dn`).
    #[arg(long = "doc-namespaces", alias = "dn", value_name = "uri", num_args = 0..=1)]
    doc_namespaces: Vec<String>,

    /// Output directory (Java `-output`, alias `-o`).
    #[arg(short = 'o', long = "output", value_name = "filename")]
    output: Option<String>,

    /// Main title (Java `-main-title`).
    #[arg(long = "main-title", value_name = "title")]
    main_title: Option<String>,

    /// Window title (Java `-window-title`).
    #[arg(long = "window-title", value_name = "title")]
    window_title: Option<String>,

    /// Footer text (Java `-footer`).
    #[arg(long = "footer", value_name = "text")]
    footer: Option<String>,

    /// Classes to exclude (Java `-exclude-classes`).
    #[arg(long = "exclude-classes", value_name = "class", num_args = 0..=1)]
    exclude_classes: Vec<String>,

    /// Sources to exclude (Java `-exclude-sources`).
    #[arg(long = "exclude-sources", value_name = "path-element", num_args = 0..=1)]
    exclude_sources: Vec<String>,

    /// Reject dependencies with doc-sources (Java `-exclude-dependencies`).
    #[arg(long = "exclude-dependencies", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    exclude_dependencies: Option<bool>,

    /// Keep intermediate XML (Java `-keep-xml`; always kept here).
    #[arg(long = "keep-xml", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    keep_xml: Option<bool>,

    /// Skip HTML generation (Java `-skip-xsl`).
    #[arg(long = "skip-xsl", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    skip_xsl: Option<bool>,

    /// Source roots (Java `-compiler.source-path`, aliases `-sp`,
    /// `-source-path`).
    #[arg(long = "compiler.source-path", alias = "source-path", alias = "sp", value_name = "path", num_args = 0..=1)]
    source_path: Vec<String>,

    /// Namespace URI → component manifest mapping (Java
    /// `-namespace`, alias `-compiler.namespaces.namespace`): two
    /// values (`uri manifest`) or one comma-joined value.
    #[arg(long = "namespace", alias = "compiler.namespaces.namespace", value_name = "uri manifest", num_args = 1..=2)]
    namespaces: Vec<String>,

    /// SWC library path (Java `-compiler.library-path`, aliases
    /// `-l`, `-library-path`).
    #[arg(short = 'l', long = "compiler.library-path", alias = "library-path", value_name = "path-element", num_args = 0..=1)]
    library_path: Vec<String>,

    /// External SWC library path (Java
    /// `-compiler.external-library-path`, aliases `-el`,
    /// `-external-library-path`).
    #[arg(long = "compiler.external-library-path", alias = "external-library-path", alias = "el", value_name = "path-element", num_args = 0..=1)]
    external_library_path: Vec<String>,

    /// `-compiler.doc` (the reference forces it true for asdoc,
    /// `AsDocAPI.java:230-234`; accepted and ignored here).
    #[arg(long = "compiler.doc", alias = "doc", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    compiler_doc: Option<bool>,

    /// `-warnings` (Java `ToolsConfiguration` toggle, default true).
    #[arg(long = "warnings", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    warnings: Option<bool>,

    /// `-lenient` (HTML error leniency; accepted, no XSL stage reads it).
    #[arg(long = "lenient", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    lenient: Option<bool>,

    /// `-date-in-footer` (accepted; the minimal HTML has no date stamp).
    #[arg(long = "date-in-footer", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    date_in_footer: Option<bool>,

    /// `-include-lookup-only` (SWC selection; see `swcinput`).
    #[arg(long = "include-lookup-only", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    include_lookup_only: Option<bool>,

    /// `-restore-builtin-classes` (internal; documented gap).
    #[arg(long = "restore-builtin-classes", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    restore_builtin_classes: Option<bool>,

    /// `-include-all-for-asdoc` (internal SWC selection switch).
    #[arg(long = "include-all-for-asdoc", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    include_all_for_asdoc: Option<bool>,

    /// Package descriptions (Java `-packages.package=name,desc`).
    #[arg(long = "packages.package", value_name = "name,description", num_args = 0..=1)]
    packages_package: Vec<String>,

    /// Templates directory (validated; XSL rendering deferred).
    #[arg(long = "templates-path", value_name = "path")]
    templates_path: Option<String>,

    /// Examples directory (validated; expansion deferred).
    #[arg(long = "examples-path", value_name = "path")]
    examples_path: Option<String>,

    /// Package description file (validated; parsing deferred).
    #[arg(long = "package-description-file", value_name = "file")]
    package_description_file: Option<String>,

    /// Left frameset width (Java `int`, default `-1`).
    #[arg(long = "left-frameset-width", value_name = "width")]
    left_frameset_width: Option<i32>,

    /// Config file(s) to layer (Java `-load-config`).
    #[arg(long = "load-config", value_name = "filename", num_args = 0..=1)]
    load_config: Vec<String>,

    /// Flex framework directory token (Java `-flexlib`/`+flexlib`).
    #[arg(long = "flexlib", value_name = "path")]
    flexlib: Option<String>,

    /// Config name token (Java `-configname`/`+configname`).
    #[arg(long = "configname", value_name = "name")]
    configname: Option<String>,

    /// Print version and exit (Java `-version` trigger: presence of
    /// the variable, whatever its boolean value — `Mxmlc.java:640-644`).
    #[arg(long = "version", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    version: Option<bool>,

    /// Print help and exit (Java `-help` greedy keyword list,
    /// `ASDocConfiguration.java:301-315`).
    #[arg(long = "help", value_name = "keyword", num_args = 0..)]
    help: Option<Vec<String>>,
}

fn expanded(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        push_list(&mut out, value);
    }
    out
}

fn expanded_paths(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        push_path_list(&mut out, value);
    }
    out
}

impl ClapArgs {
    /// Convert the clap mirror into the public [`AsdocArgs`] shape:
    /// comma-list variables expand; path variables split on `,` and
    /// `:` (Java `File.pathSeparatorChar`, `CommandLineConfigurator
    /// .java:186-192`).
    pub(crate) fn into_asdoc(self) -> AsdocArgs {
        AsdocArgs {
            doc_sources: expanded_paths(&self.doc_sources),
            doc_classes: expanded(&self.doc_classes),
            doc_namespaces: expanded(&self.doc_namespaces),
            namespaces: self.namespaces.clone(),
            output: self.output,
            main_title: self.main_title,
            window_title: self.window_title,
            footer: self.footer,
            exclude_classes: expanded(&self.exclude_classes),
            exclude_sources: expanded_paths(&self.exclude_sources),
            exclude_dependencies: self.exclude_dependencies.unwrap_or(false),
            keep_xml: self.keep_xml.unwrap_or(false),
            skip_xsl: self.skip_xsl.unwrap_or(false),
            source_path: expanded_paths(&self.source_path),
            library_path: expanded_paths(&self.library_path),
            external_library_path: expanded_paths(&self.external_library_path),
            compiler_doc: self.compiler_doc,
            warnings: self.warnings,
            lenient: self.lenient.unwrap_or(false),
            date_in_footer: self.date_in_footer,
            include_lookup_only: self.include_lookup_only.unwrap_or(false),
            restore_builtin_classes: self.restore_builtin_classes.unwrap_or(false),
            include_all_for_asdoc: self.include_all_for_asdoc.unwrap_or(false),
            packages_package: self.packages_package,
            templates_path: self.templates_path,
            examples_path: self.examples_path,
            package_description_file: self.package_description_file,
            left_frameset_width: self.left_frameset_width,
            load_config: self.load_config,
            flexlib: self.flexlib,
            configname: self.configname,
            version: self.version.is_some(),
            help_keywords: self.help.clone().unwrap_or_default(),
            help_present: self.help.is_some(),
        }
    }
}
