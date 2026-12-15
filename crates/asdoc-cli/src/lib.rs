//! `asdoc-cli`: `bin/asdoc` equivalent (minimal slice, FLEX-18).
//!
//! Documents public AS3 API from `.as`/`.mxml` sources into a
//! deterministic document model: `toplevel.xml` (reference shape,
//! `TopLevelGenerator.java:317-548`) plus `asdoc-model.json`, and
//! simple HTML pages unless `-skip-xsl` (`ASDoc.java:115-124`).
//! Extraction parses with `asc-frontend` (doc comments are scanned
//! from source text because that lexer skips comments — see
//! `comment`) and `flex-mxml` for MXML components.
//!
//! Deferred (documented gaps, not silently dropped):
//! - Reference XSL templates/CSS/JS fidelity: HTML is plain,
//!   template-free pages (no `-templates-path` rendering).
//! - Library/SWC input for `-doc-classes`/`-doc-namespaces`
//!   (source roots only via `-doc-sources`/`-source-path`),
//!   `-load-config` layering, package description files.
//! - Inherited-member documentation and the reference's synthetic
//!   members (event-dispatcher methods, `[Bindable]` accessors):
//!   only declared members are extracted, though declared
//!   `extends`/`implements` are recorded.
//! - `Vector.<T>` type mangling in `toplevel.xml` (`Vector$int`):
//!   generic types keep source form there (JSON/HTML always do).
//! - On source parse errors the reference aborts before output; here
//!   the file is skipped, its diagnostic printed, outputs are still
//!   written for the rest, and the exit code is 1. (Some real SDK
//!   files hit `asc-frontend` subset gaps today, e.g.
//!   namespace-qualified `static var` declarations.)
//! - Multiple bindings in one `var` (`var a:int, b:int`) are all
//!   documented; the reference drops later bindings (probe evidence).

pub mod args;
pub(crate) mod clap_args;
pub mod comment;
pub mod discover;
pub mod extract_as;
pub mod extract_mxml;
pub mod help;
pub mod html;
pub mod json;
pub mod model;
pub mod xml;

use std::path::Path;
use std::process::ExitCode;

use html::HtmlOptions;

/// Run one `asdoc` invocation writing to the given streams.
pub fn run(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let args = match args::AsdocArgs::parse(raw) {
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
    if args.help {
        let _ = write!(stdout, "{}", help::start_message());
        return ExitCode::SUCCESS;
    }
    if let Some(error) = args.validation_error() {
        let _ = write!(stdout, "{}", help::start_message());
        let _ = write!(stderr, "{error}\n{}", help::HELP_SUFFIX);
        return ExitCode::from(1);
    }
    let roots: &[String] = if args.doc_sources.is_empty() {
        &args.source_path
    } else {
        &args.doc_sources
    };
    if roots.is_empty() {
        let _ = write!(stdout, "{}", help::start_message());
        let _ = write!(
            stderr,
            "Error: -doc-classes/-doc-namespaces require -doc-sources or -source-path roots (library/SWC input is not supported).\n{}",
            help::HELP_SUFFIX
        );
        return ExitCode::from(1);
    }
    let (files, mut errors) = discover::collect_files(roots, &args.exclude_sources);
    let mut document = model::Document::default();
    for file in &files {
        match extract_file(file) {
            Ok(part) => document.absorb(part),
            Err(line) => errors.push(line),
        }
    }
    document.filter(&args);
    let output = Path::new(args.output_dir());
    let opts = HtmlOptions {
        main_title: args.main_title.clone().unwrap_or_default(),
        window_title: args.window_title.clone().unwrap_or_default(),
        footer: args.footer.clone().unwrap_or_default(),
    };
    let mut failed = false;
    if let Err(error) = write_outputs(&document, output, &args, &opts) {
        let _ = writeln!(stderr, "Error: {error}");
        failed = true;
    }
    for line in &errors {
        let _ = writeln!(stderr, "{line}");
    }
    if failed || !errors.is_empty() {
        return ExitCode::from(1);
    }
    let location = format!("{}/", args.output_dir().trim_end_matches('/'));
    let _ = writeln!(stdout, "Documentation was created in {location}");
    ExitCode::SUCCESS
}

fn write_outputs(
    document: &model::Document,
    output: &Path,
    args: &args::AsdocArgs,
    opts: &HtmlOptions,
) -> Result<(), String> {
    std::fs::create_dir_all(output).map_err(|e| format!("{}: {e}", output.display()))?;
    std::fs::write(
        output.join("toplevel.xml"),
        xml::emit_toplevel_xml(document),
    )
    .map_err(|e| format!("{}: {e}", output.display()))?;
    std::fs::write(output.join("asdoc-model.json"), json::emit_json(document))
        .map_err(|e| format!("{}: {e}", output.display()))?;
    if !args.skip_xsl {
        html::emit_html(document, output, opts)?;
    }
    Ok(())
}

/// Extract one source file; `Err` is one diagnostic line.
fn extract_file(path: &Path) -> Result<model::Document, String> {
    let displayed = path.display().to_string();
    let src = std::fs::read_to_string(path).map_err(|e| format!("{displayed}: {e}"))?;
    let is_mxml = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mxml"));
    if is_mxml {
        return extract_mxml::extract_mxml(&src, &displayed);
    }
    let program = asc_frontend::parser::parse(&src)
        .map_err(|e| format!("{displayed}:{}:{}: {}", e.line, e.column, e.message))?;
    Ok(extract_as::extract_source(&src, &displayed, &program))
}
