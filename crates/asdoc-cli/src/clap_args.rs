//! `clap` derive surface for `asdoc`: single-dash Java spellings are
//! rewritten first ([`normalize_java_flags`], as in `compc-cli`), then
//! parsed into [`ClapArgs`]; the caller maps failures back to the
//! reference-shaped error line.

use clap::Parser;

use crate::args::{AsdocArgs, push_list};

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
    "templates-path",
    "examples-path",
    "package-description-file",
    "left-frameset-width",
    "source-path",
    "compiler.source-path",
];

pub(crate) fn normalize_java_flags(args: &[String]) -> Vec<String> {
    args.iter()
        .map(|arg| {
            // `+=` is Java's append spelling: `--flag+=v` would hand
            // clap the value `+=v`, so rewrite to `--flag=v` and match
            // the base name (trailing `+`) against the table.
            for token in ["flexlib", "configname"] {
                if let Some(rest) = arg.strip_prefix('+').and_then(|r| r.strip_prefix(token))
                    && (rest.is_empty() || rest.starts_with('='))
                {
                    return format!("--{token}{rest}");
                }
            }
            if let Some(rest) = arg.strip_prefix('-')
                && !rest.starts_with('-')
            {
                let (name_part, value_part) = match rest.find('=') {
                    Some(eq) => (&rest[..eq], Some(&rest[eq + 1..])),
                    None => (rest, None),
                };
                let base = name_part.strip_suffix('+').unwrap_or(name_part);
                // Dotted names are always long flags; single-char
                // alphas are shorts (`-o`, `-ds` is two chars but a
                // Java alias, handled below).
                let is_alias = matches!(base, "ds" | "dc" | "dn");
                let is_long = is_alias
                    || base.contains('.')
                    || base.contains('-')
                    || JAVA_LONG_FLAGS.contains(&base)
                    || base.len() > 1;
                if is_long {
                    return match value_part {
                        Some(value) => {
                            let value = value.strip_prefix('+').unwrap_or(value);
                            format!("--{base}={value}")
                        }
                        None => format!("--{base}"),
                    };
                }
                if let Some(value) = value_part
                    && name_part.ends_with('+')
                {
                    let value = value.strip_prefix('+').unwrap_or(value);
                    return format!("-{base}={value}");
                }
            }
            arg.clone()
        })
        .collect()
}

/// `asdoc` command-line surface (covered subset), clap derive mirror
/// of [`AsdocArgs`]. Disabled built-in help/version: `-help`/`-version`
/// are reference triggers handled by the caller.
#[derive(Debug, Parser)]
#[allow(
    dead_code,
    reason = "templates-path/examples-path/package-description-file/left-frameset-width/load-config/flexlib are accepted-and-ignored covered-set inputs (deferred)"
)]
#[command(
    name = "asdoc-cli",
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

    /// Source roots for doc-classes selection (Java `-compiler.source-path`).
    #[arg(long = "compiler.source-path", alias = "source-path", value_name = "path", num_args = 0..=1)]
    source_path: Vec<String>,

    /// Templates directory (accepted, deferred).
    #[arg(long = "templates-path", value_name = "path")]
    templates_path: Option<String>,

    /// Examples directory (accepted, deferred).
    #[arg(long = "examples-path", value_name = "path")]
    examples_path: Option<String>,

    /// Package description file (accepted, deferred).
    #[arg(long = "package-description-file", value_name = "file")]
    package_description_file: Option<String>,

    /// Left frameset width (accepted, deferred).
    #[arg(long = "left-frameset-width", value_name = "width")]
    left_frameset_width: Option<String>,

    /// Config file(s) to layer (accepted, deferred).
    #[arg(long = "load-config", value_name = "filename", num_args = 0..=1)]
    load_config: Vec<String>,

    /// Flex framework directory (accepted; unused without templates).
    #[arg(long = "flexlib", value_name = "path")]
    flexlib: Option<String>,

    /// Config name (accepted, unused).
    #[arg(long = "configname", value_name = "name")]
    configname: Option<String>,

    /// Print version and exit (Java `-version` trigger).
    #[arg(long = "version", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    version: Option<bool>,

    /// Print the start message and exit (Java `-help` trigger).
    #[arg(long = "help", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    help: Option<bool>,
}

fn expanded(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        push_list(&mut out, value);
    }
    out
}

impl ClapArgs {
    /// Convert the clap mirror into the public [`AsdocArgs`] shape:
    /// comma-list variables expand.
    pub(crate) fn into_asdoc(self) -> AsdocArgs {
        AsdocArgs {
            doc_sources: expanded(&self.doc_sources),
            doc_classes: expanded(&self.doc_classes),
            doc_namespaces: expanded(&self.doc_namespaces),
            output: self.output,
            main_title: self.main_title,
            window_title: self.window_title,
            footer: self.footer,
            exclude_classes: expanded(&self.exclude_classes),
            exclude_sources: expanded(&self.exclude_sources),
            exclude_dependencies: self.exclude_dependencies.unwrap_or(false),
            keep_xml: self.keep_xml.unwrap_or(false),
            skip_xsl: self.skip_xsl.unwrap_or(false),
            source_path: expanded(&self.source_path),
            templates_path: self.templates_path,
            examples_path: self.examples_path,
            package_description_file: self.package_description_file,
            left_frameset_width: self.left_frameset_width,
            load_config: self.load_config,
            flexlib: self.flexlib,
            configname: self.configname,
            version: self.version.unwrap_or(false),
            help: self.help.unwrap_or(false),
        }
    }
}
