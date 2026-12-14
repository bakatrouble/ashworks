//! `compc` command-line parsing (the covered configuration-variable set).
//!
//! Java's `CommandLineConfigurator` accepts `-name=value` / `--name=value`
//! (and `+=` for list variables); a value-less option either has a boolean
//! default or consumes the next token. Only the variables the compc
//! pipeline reads are modelled here — unknown names are reported like the
//! reference (`command line: Error: unknown configuration variable`).
//!
//! Path-valued lists are kept verbatim (relative paths resolve against the
//! invocation directory, as in Java). `-include-file` and namespace entries
//! carry a comma pair, so they are *not* split at parse time.

/// Parsed `compc` invocation.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CompcArgs {
    pub output: Option<String>,
    pub directory: bool,
    /// `-include-classes` (dotted class names, comma lists kept raw).
    pub include_classes: Vec<String>,
    /// `-include-sources` (directories of `.as`/`.mxml` sources).
    pub include_sources: Vec<String>,
    /// `-include-namespaces` (namespace URIs).
    pub include_namespaces: Vec<String>,
    /// `-include-resource-bundles` (bundle names).
    pub include_resource_bundles: Vec<String>,
    /// `-include-file` (`zipName,sourcePath` pairs, raw).
    pub include_files: Vec<String>,
    /// `-compiler.include-libraries` (SWC paths, linked into the output).
    pub include_libraries: Vec<String>,
    /// `-compiler.external-library-path` (SWCs resolved but not linked).
    pub external_library_path: Vec<String>,
    /// `-compiler.library-path` (SWCs resolved and normally linked).
    pub library_path: Vec<String>,
    /// `-compiler.namespaces.namespace` (`uri,manifest` pairs, raw).
    pub namespaces: Vec<String>,
    /// `-source-path` / `-compiler.source-path` entries.
    pub source_path: Vec<String>,
    pub link_report: Option<String>,
    pub size_report: Option<String>,
    pub target_player: Option<String>,
    /// `-locale` (comma lists kept raw).
    pub locale: Vec<String>,
    /// `-compiler.keep-as3-metadata` (names kept in bytecode/catalog).
    pub keep_as3_metadata: Vec<String>,
    /// `-compute-digest` (catalog `<digests>`; the reference default is on).
    pub compute_digest: Option<bool>,
    /// `-compiler.debug` (compc default on: `DefaultsConfigurator
    /// .loadCompcDefaults`); `None` leaves the config layers to decide.
    pub debug: Option<bool>,
    pub flexlib: Option<String>,
    pub configname: Option<String>,
    pub load_config: Vec<String>,
    pub version: bool,
    pub help: bool,
}

/// Parse failure carrying the reference-shaped stderr line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Full stderr body, including the help suffix.
    pub line: String,
}

impl ParseError {
    fn new(body: &str) -> Self {
        Self {
            line: format!("{body}\n{}", crate::help::HELP_SUFFIX),
        }
    }
}

fn boolean(name: &str, value: Option<&str>) -> Result<bool, ParseError> {
    match value {
        None | Some("true") => Ok(true),
        Some("false") => Ok(false),
        Some(other) => Err(ParseError::new(&format!(
            "command line: Error: invalid value '{other}' for configuration variable '{name}'"
        ))),
    }
}

/// Append a comma-list variable's pieces, trimming blanks.
fn push_list(target: &mut Vec<String>, value: &str) {
    for piece in value.split(',') {
        let piece = piece.trim();
        if !piece.is_empty() {
            target.push(piece.to_string());
        }
    }
}

impl CompcArgs {
    /// Parse argv (without the program name).
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "one match arm per reference configuration variable; a table would obscure the CLI names"
    )]
    pub fn parse(raw: &[String]) -> Result<Self, ParseError> {
        let mut args = Self::default();
        let mut i = 0;
        while i < raw.len() {
            let arg = &raw[i];
            if !arg.starts_with('-') && !arg.starts_with('+') {
                // compc has no file-spec argument; a bare token is ignored
                // by the reference configuration scan.
                i += 1;
                continue;
            }
            let trimmed = arg.trim_start_matches(['-', '+']);
            let (mut name, inline) = match trimmed.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (trimmed, None),
            };
            // `+=` is the list-append spelling; the append flag itself is
            // irrelevant here because every list variable accumulates.
            name = name.trim_end_matches('+');
            let mut value = inline;
            // A value-less *non-boolean* option consumes the next token, as
            // the reference `CommandLineConfigurator` does.
            if value.is_none() && i + 1 < raw.len() && !raw[i + 1].starts_with(['-', '+']) {
                value = Some(raw[i + 1].clone());
                i += 1;
            }
            let v = value.as_deref();
            match name {
                "output" | "o" => args.output = v.map(str::to_string),
                "directory" => args.directory = boolean(name, v)?,
                "include-classes" => {
                    if let Some(v) = v {
                        push_list(&mut args.include_classes, v);
                    }
                }
                "include-sources" => {
                    if let Some(v) = v {
                        push_list(&mut args.include_sources, v);
                    }
                }
                "include-namespaces" => {
                    if let Some(v) = v {
                        push_list(&mut args.include_namespaces, v);
                    }
                }
                "include-resource-bundles" => {
                    if let Some(v) = v {
                        push_list(&mut args.include_resource_bundles, v);
                    }
                }
                "include-file" => {
                    if let Some(v) = v {
                        args.include_files.push(v.to_string());
                    }
                }
                "include-libraries" | "compiler.include-libraries" => {
                    if let Some(v) = v {
                        push_list(&mut args.include_libraries, v);
                    }
                }
                "compiler.external-library-path" | "external-library-path" => {
                    if let Some(v) = v {
                        push_list(&mut args.external_library_path, v);
                    }
                }
                "compiler.library-path" | "library-path" => {
                    if let Some(v) = v {
                        push_list(&mut args.library_path, v);
                    }
                }
                "compiler.namespaces.namespace" | "namespace" => {
                    if let Some(v) = v {
                        args.namespaces.push(v.to_string());
                    }
                }
                "source-path" | "compiler.source-path" => {
                    if let Some(v) = v {
                        push_list(&mut args.source_path, v);
                    }
                }
                "link-report" => args.link_report = v.map(str::to_string),
                "size-report" => args.size_report = v.map(str::to_string),
                "target-player" => args.target_player = v.map(str::to_string),
                "locale" | "compiler.locale" => {
                    if let Some(v) = v {
                        push_list(&mut args.locale, v);
                    }
                }
                "keep-as3-metadata" | "compiler.keep-as3-metadata" => {
                    if let Some(v) = v {
                        push_list(&mut args.keep_as3_metadata, v);
                    }
                }
                "compute-digest" => args.compute_digest = Some(boolean(name, v)?),
                "debug" | "compiler.debug" => args.debug = Some(boolean(name, v)?),
                "flexlib" => args.flexlib = v.map(str::to_string),
                "configname" => args.configname = v.map(str::to_string),
                "load-config" => {
                    if let Some(v) = v {
                        args.load_config.push(v.to_string());
                    }
                }
                "version" => args.version = true,
                "help" => args.help = true,
                // Compiler flags accepted but not used by the covered cases.
                "benchmark" | "strict" | "verbose-stacktraces" => {}
                _ => {
                    return Err(ParseError::new(&format!(
                        "command line: Error: unknown configuration variable '{name}'"
                    )));
                }
            }
            i += 1;
        }
        Ok(args)
    }

    /// Expanded `-locale` values (CLI wins over the config default).
    #[must_use]
    pub fn cli_locales(&self) -> Vec<String> {
        let mut out = Vec::new();
        for value in &self.locale {
            push_list(&mut out, value);
        }
        out
    }
}
