//! `asdoc-cli`: `bin/asdoc` equivalent (slice 1, FLEX-18).
//!
//! Behavior map and Java citations live in `docs/workflow/asdoc.md`.
//! Pipeline: `+token` extraction, clap parsing over normalized Java
//! spellings, `-load-config` layering through the shared
//! `flex-config` resolver (library path), configuration validation in
//! reference order, SWC library loading through `flex-swc`
//! (`swcinput`), source selection/dependency closure (`select`),
//! `@inheritDoc` resolution (`inherit`), then deterministic outputs:
//! `toplevel.xml` (reference record shapes, `TopLevelGenerator`),
//! `asdoc-model.json` (Rust extra), and minimal real HTML pages
//! unless `-skip-xsl`.
//!
//! Documented gaps (see `docs/workflow/asdoc.md` "Remaining gaps"):
//! no XSLT/template/CSS/JS rendering (plain derived HTML instead),
//! no metadata-specialized XML attributes, source-comment whitespace
//! is normalized, `Vector.<T>` keeps source form, SWC catalog has no
//! doc comments (never fabricated), bare value references are
//! suppressed under open (SWC) ancestry,
//! `-package-description-file` and `-examples-path` contents are
//! validated but not consumed. Compilation aborts before output on
//! the first failing barrier stage (parse, definition count,
//! header, signature, literal-signature, field/body references),
//! exiting with the error count.

pub mod args;
pub mod body;
pub(crate) mod builtins;
#[path = "builtins.generated.rs"]
mod builtins_generated;
pub(crate) mod callroot;
pub(crate) mod chain;
pub(crate) mod clap_args;
pub(crate) mod classwalk;
pub(crate) mod coercion;
pub mod comment;
pub mod config;
pub(crate) mod conflict;
pub(crate) mod conflictlocal;
pub(crate) mod conflicttop;
pub(crate) mod constdefault;
pub(crate) mod controlwalk;
pub mod diag;
pub mod discover;
pub mod extract_as;
pub mod extract_mxml;
pub(crate) mod fielddefault;
pub mod help;
pub mod help_vars;
pub mod html;
pub mod inherit;
pub(crate) mod inheritconflict;
pub(crate) mod inheritmatrix;
pub(crate) mod interfacewalk;
pub(crate) mod javapos;
pub mod json;
pub(crate) mod lint;
pub mod manifest;
pub mod member;
pub(crate) mod memberdecl;
pub(crate) mod memberwalk;
pub mod model;
pub(crate) mod negarg;
pub(crate) mod negresolve;
pub(crate) mod nested;
pub mod news;
pub(crate) mod news_walk;
pub(crate) mod paramdefault;
pub mod parpool;
pub mod precollect;
pub mod resolve;
pub(crate) mod rootref;
pub mod select;
pub mod sigrefs;
pub(crate) mod stages;
pub mod surface;
pub mod swcinput;
pub(crate) mod typekey;
pub mod universe;
pub mod validate;
pub mod walk;
pub mod xml;
pub(crate) mod xml_genco;
pub mod xml_meta;

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::process::ExitCode;

use crate::asdoc::html::HtmlOptions;
use flex_config::TokenContext;

/// Run one `asdoc` invocation writing to the given streams.
pub fn run(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let (filtered, custom_tokens) = match config::extract_plus_tokens(raw) {
        Ok(pair) => pair,
        Err(name) => {
            return config_error_exit(
                &format!("command line: Error: no value provided for token '{name}'"),
                stdout,
                stderr,
            );
        }
    };
    let args = match args::AsdocArgs::parse(&filtered) {
        Ok(args) => args,
        Err(error) => {
            let _ = write!(stdout, "{}", help::start_message());
            let _ = write!(stderr, "{}", error.line);
            return ExitCode::from(1);
        }
    };
    if args.version {
        let _ = write!(stdout, "{}", help::version_string());
        return ExitCode::SUCCESS;
    }
    if args.help() {
        let keywords = help::help_keywords(&args);
        let _ = write!(
            stdout,
            "{}\n\n{}",
            help::HELP_START_MESSAGE,
            help::usage(&keywords)
        );
        let _ = writeln!(stdout);
        return ExitCode::SUCCESS;
    }
    let mut args = args;
    let tokens = config::token_context(&args, &custom_tokens);
    config::expand_args(&mut args, &tokens);
    execute(&args, &tokens, stdout, stderr)
}

/// Config-layer resolution and commit/validate checks before the
/// compile pipeline (`Mxmlc.processConfiguration` order).
fn execute(
    args: &args::AsdocArgs,
    tokens: &TokenContext,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    // `-load-config` layers resolve before commit-time checks; the
    // reference prints `Loading configuration file …` lines first.
    let library_path = match config::resolve_library_path(args, tokens, stdout, stderr) {
        Ok(path) => path,
        Err(line) => return config_error_exit(&line, stdout, stderr),
    };
    let namespace_pairs = match manifest::namespace_pairs(&args.namespaces) {
        Ok(pairs) => pairs,
        Err(line) => return config_error_exit(&line, stdout, stderr),
    };
    let namespace_map = match manifest::load_namespace_map(&namespace_pairs) {
        Ok(map) => map,
        Err(line) => return config_error_exit(&line, stdout, stderr),
    };
    if let Some(error) = args.validation_error() {
        let _ = write!(stdout, "{}", help::start_message());
        let _ = write!(stderr, "{error}\n{}", help::HELP_SUFFIX);
        return ExitCode::from(1);
    }
    run_pipeline(args, library_path, &namespace_map, stdout, stderr)
}

/// SWC loading, selection/extraction and output emission.
fn run_pipeline(
    args: &args::AsdocArgs,
    library_path: Vec<String>,
    namespace_map: &BTreeMap<String, String>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let mut swc_entries = library_path;
    swc_entries.extend(args.external_library_path.iter().cloned());
    let swc_inputs = match swcinput::load(&swc_entries) {
        Ok(inputs) => inputs,
        Err(error) => {
            let _ = writeln!(stderr, "Error: {}", error.message);
            let _ = writeln!(stderr);
            return ExitCode::from(1);
        }
    };
    let selection = match select::collect(
        args,
        namespace_map,
        &swc_inputs.class_names,
        &swc_inputs.member_tables,
    ) {
        Ok(selection) => selection,
        Err(select::SelectFailure::Config(line)) => {
            return config_error_exit(&line, stdout, stderr);
        }
        Err(select::SelectFailure::Compile(line)) => {
            let _ = writeln!(stderr, "{line}");
            let _ = writeln!(stderr);
            return ExitCode::from(1);
        }
        Err(select::SelectFailure::CompileAborted { blocks, warnings }) => {
            // Reference: compilation aborts before any output and
            // `main` exits with the error count (`ASDoc.java:52-56`).
            // Lint warnings for error-free units follow the errors
            // and never affect the exit code.
            for block in &blocks {
                let _ = writeln!(stderr, "{block}");
                let _ = writeln!(stderr);
            }
            for block in &warnings {
                let _ = writeln!(stderr, "{block}");
                let _ = writeln!(stderr);
            }
            return ExitCode::from(u8::try_from(blocks.len()).unwrap_or(u8::MAX));
        }
    };
    for block in &selection.lint_warnings {
        let _ = writeln!(stderr, "{block}");
        let _ = writeln!(stderr);
    }
    let output = Path::new(args.output_dir());
    let opts = HtmlOptions {
        main_title: args.main_title.clone().unwrap_or_default(),
        window_title: args.window_title.clone().unwrap_or_default(),
        footer: args.footer.clone().unwrap_or_default(),
    };
    let mut failed = false;
    if let Err(error) = write_outputs(
        &selection.document,
        output,
        args,
        &opts,
        &swc_inputs.class_names,
    ) {
        let _ = writeln!(stderr, "Error: {error}");
        failed = true;
    }
    for warning in &selection.warnings {
        let _ = writeln!(stderr, "Warning: {warning}");
        let _ = writeln!(stderr);
    }
    if failed {
        return ExitCode::from(1);
    }
    if !args.skip_xsl {
        let location = format!("{}/", config::absolutize(args.output_dir()));
        let _ = writeln!(stdout, "Documentation was created in {location}");
    }
    // Reference `finally` cleanup (`ASDoc.java:146-151`) removes
    // `toplevel.xml` unless `-keep-xml`; gated here on an explicit
    // `-templates-path` since the default template tree is not
    // resolved in hermetic runs (documented gap).
    if !args.keep_xml && args.templates_path.is_some() {
        let _ = std::fs::remove_file(output.join("toplevel.xml"));
    }
    ExitCode::SUCCESS
}

fn config_error_exit(
    line: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let _ = write!(stdout, "{}", help::start_message());
    let _ = writeln!(stderr, "{line}");
    let _ = write!(stderr, "{}", help::HELP_SUFFIX);
    ExitCode::from(1)
}

fn write_outputs(
    document: &model::Document,
    output: &Path,
    args: &args::AsdocArgs,
    opts: &HtmlOptions,
    swc_classes: &HashSet<String>,
) -> Result<(), String> {
    std::fs::create_dir_all(output).map_err(|e| format!("{}: {e}", output.display()))?;
    let ctx = resolve::RefContext::new(document, swc_classes);
    std::fs::write(
        output.join("toplevel.xml"),
        xml::emit_toplevel_xml_with(document, &ctx),
    )
    .map_err(|e| format!("{}: {e}", output.display()))?;
    std::fs::write(output.join("asdoc-model.json"), json::emit_json(document))
        .map_err(|e| format!("{}: {e}", output.display()))?;
    if !args.skip_xsl {
        html::emit_html(document, output, opts)?;
    }
    Ok(())
}

/// One parsed unit: the extracted document part (when the parse
/// succeeded), its compile surface, and any parse error blocks.
pub(crate) struct ParsedFile {
    pub document: Option<model::Document>,
    pub surface: Option<surface::Surface>,
    pub src: String,
    pub blocks: Vec<String>,
}

/// Parse and extract one source file, collecting every syntax
/// diagnostic (`asc-frontend::parser::parse_all`, mirroring the
/// reference parser recovery) as `ConsoleLogger`-shaped blocks.
pub(crate) fn parse_file(path: &Path) -> ParsedFile {
    let displayed = path.display().to_string();
    let src = match std::fs::read_to_string(path) {
        Ok(src) => src,
        Err(e) => {
            return ParsedFile {
                document: None,
                surface: None,
                src: String::new(),
                blocks: vec![format!("{displayed}: {e}")],
            };
        }
    };
    let is_mxml = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mxml"));
    if is_mxml {
        return match extract_mxml::extract_mxml(&src, &displayed) {
            Ok((document, surface)) => ParsedFile {
                document: Some(document),
                surface: Some(surface),
                src,
                blocks: Vec::new(),
            },
            Err(blocks) => ParsedFile {
                document: None,
                surface: None,
                src,
                blocks,
            },
        };
    }
    match asc_frontend::parser::parse_all(&src) {
        Ok(program) => ParsedFile {
            document: Some(extract_as::extract_source(&src, &displayed, &program)),
            surface: Some(walk::analyze_surface(&src, &program)),
            src,
            blocks: Vec::new(),
        },
        Err(errors) => ParsedFile {
            document: None,
            surface: None,
            blocks: errors
                .iter()
                .map(|e| diag::error_block_at(&displayed, &src, e.line, e.column, &e.message))
                .collect(),
            src,
        },
    }
}
