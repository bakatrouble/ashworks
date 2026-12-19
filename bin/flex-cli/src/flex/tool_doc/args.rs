//! `flex doc` argument surface (see [`super`] for the run
//! path): the clap mirror of the legacy `asdoc` variable set
//! (`flex_asdoc::args::AsdocArgs`).

use clap::Args as ClapArgs;
use flex_asdoc::args::AsdocArgs;

/// `flex doc` arguments (the `AsdocArgs` variable set).
// The bool tri-states mirror the legacy toggle set, so the
// struct is legitimately wide.
#[derive(Debug, ClapArgs)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one Option<bool> per asdoc boolean variable; mirrors the legacy surface"
)]
pub struct DocArgs {
    /// Source directories/files of `.as`/`.mxml` to document
    /// (repeatable; legacy `-doc-sources`).
    #[arg(
        long = "doc-sources",
        visible_alias = "ds",
        value_name = "path-element"
    )]
    pub doc_sources: Vec<String>,

    /// Classes to document (repeatable, dotted names; legacy
    /// `-doc-classes`).
    #[arg(long = "doc-classes", visible_alias = "dc", value_name = "class")]
    pub doc_classes: Vec<String>,

    /// Namespace URIs to document (repeatable; legacy
    /// `-doc-namespaces`).
    #[arg(long = "doc-namespaces", visible_alias = "dn", value_name = "uri")]
    pub doc_namespaces: Vec<String>,

    /// Namespace URI → manifest mapping (repeatable; one
    /// `uri manifest` pair or a comma-joined value; legacy
    /// `-namespace`).
    #[arg(
        long = "namespace",
        visible_alias = "compiler.namespaces.namespace",
        value_name = "uri manifest",
        num_args = 1..=2
    )]
    pub namespaces: Vec<String>,

    /// Output directory (default `asdoc-output`; legacy `-output`).
    #[arg(short = 'o', long = "output", value_name = "directory")]
    pub output: Option<String>,

    /// Main title for the generated pages (legacy `-main-title`).
    #[arg(long = "main-title", value_name = "title")]
    pub main_title: Option<String>,

    /// Window title for the generated pages (legacy `-window-title`).
    #[arg(long = "window-title", value_name = "title")]
    pub window_title: Option<String>,

    /// Footer text for the generated pages (legacy `-footer`).
    #[arg(long = "footer", value_name = "text")]
    pub footer: Option<String>,

    /// Classes to exclude (repeatable, dotted; legacy
    /// `-exclude-classes`).
    #[arg(long = "exclude-classes", value_name = "class")]
    pub exclude_classes: Vec<String>,

    /// Sources to exclude while walking (repeatable; legacy
    /// `-exclude-sources`).
    #[arg(long = "exclude-sources", value_name = "path-element")]
    pub exclude_sources: Vec<String>,

    /// Exclude dependencies of documented classes
    /// (`--exclude-dependencies[=<bool>]`).
    #[arg(
        long = "exclude-dependencies",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub exclude_dependencies: Option<bool>,

    /// Keep the intermediate XML (`--keep-xml[=<bool>]`; the
    /// library always keeps it).
    #[arg(
        long = "keep-xml",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub keep_xml: Option<bool>,

    /// Skip HTML generation, emit only the machine-readable
    /// model (`--skip-xsl[=<bool>]`).
    #[arg(
        long = "skip-xsl",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub skip_xsl: Option<bool>,

    /// Source roots searched for selected classes (repeatable;
    /// legacy `-compiler.source-path`).
    #[arg(
        long = "source-path",
        visible_alias = "compiler.source-path",
        visible_alias = "sp",
        value_name = "path"
    )]
    pub source_path: Vec<String>,

    /// SWC library path (repeatable; legacy
    /// `-compiler.library-path`).
    #[arg(
        short = 'l',
        long = "library-path",
        visible_alias = "compiler.library-path",
        value_name = "path-element"
    )]
    pub library_path: Vec<String>,

    /// External SWC library path (repeatable; legacy
    /// `-compiler.external-library-path`).
    #[arg(
        long = "external-library-path",
        visible_alias = "compiler.external-library-path",
        visible_alias = "el",
        value_name = "path-element"
    )]
    pub external_library_path: Vec<String>,

    /// Force `compiler.doc` (`--compiler.doc[=<bool>]`; the
    /// reference forces it true for asdoc).
    #[arg(
        long = "compiler.doc",
        visible_alias = "doc",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub compiler_doc: Option<bool>,

    /// Emit warnings (`--warnings[=<bool>]`, default true).
    #[arg(
        long = "warnings",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub warnings: Option<bool>,

    /// Lenient HTML handling (`--lenient[=<bool>]`).
    #[arg(
        long = "lenient",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub lenient: Option<bool>,

    /// Include the build date in page footers
    /// (`--date-in-footer[=<bool>]`, default true).
    #[arg(
        long = "date-in-footer",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub date_in_footer: Option<bool>,

    /// Include lookup-only SWC entries (`--include-lookup-only[=<bool>]`).
    #[arg(
        long = "include-lookup-only",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub include_lookup_only: Option<bool>,

    /// Restore builtin classes (internal switch,
    /// `--restore-builtin-classes[=<bool>]`).
    #[arg(
        long = "restore-builtin-classes",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub restore_builtin_classes: Option<bool>,

    /// Include all SWC entries for asdoc (internal switch,
    /// `--include-all-for-asdoc[=<bool>]`).
    #[arg(
        long = "include-all-for-asdoc",
        value_name = "BOOL",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub include_all_for_asdoc: Option<bool>,

    /// Package description `name,description` (repeatable;
    /// legacy `-packages.package`).
    #[arg(long = "packages.package", value_name = "name,description")]
    pub packages_package: Vec<String>,

    /// Templates directory (validated; legacy `-templates-path`).
    #[arg(long = "templates-path", value_name = "path")]
    pub templates_path: Option<String>,

    /// Examples directory (validated; legacy `-examples-path`).
    #[arg(long = "examples-path", value_name = "path")]
    pub examples_path: Option<String>,

    /// Package description file (validated; legacy
    /// `-package-description-file`).
    #[arg(long = "package-description-file", value_name = "file")]
    pub package_description_file: Option<String>,

    /// Left frameset width in pixels (legacy `-left-frameset-width`).
    #[arg(long = "left-frameset-width", value_name = "width")]
    pub left_frameset_width: Option<i32>,

    /// Config file(s) to layer (repeatable; legacy `-load-config`).
    #[arg(long = "load-config", value_name = "filename")]
    pub load_config: Vec<String>,

    /// Flex framework directory token (`+flexlib`).
    #[arg(long = "flexlib", value_name = "path")]
    pub flexlib: Option<String>,

    /// Config name token (`+configname`).
    #[arg(long = "configname", value_name = "name")]
    pub configname: Option<String>,

    /// AIR documentation (`aasdoc`): use the `air` config
    /// unless `--configname` is given explicitly.
    #[arg(long = "air")]
    pub air: bool,

    /// Replace stdout with a JSON document (stderr
    /// diagnostics forward verbatim).
    #[arg(long)]
    pub json: bool,
}

/// Comma-list expansion (legacy adapter conversion: split,
/// trim, drop blanks).
fn expanded(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                out.push(piece.to_string());
            }
        }
    }
    out
}

/// Path-list expansion (also split on `File.pathSeparatorChar`).
fn expanded_paths(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        for piece in value.split([',', ':']) {
            let piece = piece.trim();
            if !piece.is_empty() {
                out.push(piece.to_string());
            }
        }
    }
    out
}

/// The typed library config for one modern invocation.
pub(crate) fn library_config(args: &DocArgs) -> AsdocArgs {
    AsdocArgs {
        doc_sources: expanded_paths(&args.doc_sources),
        doc_classes: expanded(&args.doc_classes),
        doc_namespaces: expanded(&args.doc_namespaces),
        namespaces: args.namespaces.clone(),
        output: args.output.clone(),
        main_title: args.main_title.clone(),
        window_title: args.window_title.clone(),
        footer: args.footer.clone(),
        exclude_classes: expanded(&args.exclude_classes),
        exclude_sources: expanded_paths(&args.exclude_sources),
        exclude_dependencies: args.exclude_dependencies.unwrap_or(false),
        keep_xml: args.keep_xml.unwrap_or(false),
        skip_xsl: args.skip_xsl.unwrap_or(false),
        source_path: expanded_paths(&args.source_path),
        library_path: expanded_paths(&args.library_path),
        external_library_path: expanded_paths(&args.external_library_path),
        compiler_doc: args.compiler_doc,
        warnings: args.warnings,
        lenient: args.lenient.unwrap_or(false),
        date_in_footer: args.date_in_footer,
        include_lookup_only: args.include_lookup_only.unwrap_or(false),
        restore_builtin_classes: args.restore_builtin_classes.unwrap_or(false),
        include_all_for_asdoc: args.include_all_for_asdoc.unwrap_or(false),
        packages_package: args.packages_package.clone(),
        templates_path: args.templates_path.clone(),
        examples_path: args.examples_path.clone(),
        package_description_file: args.package_description_file.clone(),
        left_frameset_width: args.left_frameset_width,
        load_config: args.load_config.clone(),
        flexlib: args.flexlib.clone(),
        configname: args
            .configname
            .clone()
            .or_else(|| args.air.then(|| "air".to_string())),
    }
}
