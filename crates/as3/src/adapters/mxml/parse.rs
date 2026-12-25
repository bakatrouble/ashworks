//! MXML document parsing with element-level recovery (extracted from
//! the `MxmlAdapter` module so the adapter stays under the line cap).

use super::super::embed;
use crate::adapters::mxml_model::mxml_root_local;
use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::resolve::probe::record_path_exists;
use ash_resolve::{CompileError, ReportedCode, Source, Stage};

/// Parse MXML with element-level recovery (`parse_all`): every sibling
/// error is reported in reference order; blocks use the file-level
/// `{path}: Error: {msg}` shape unless the variant carries a position,
/// which renders the reference block (prolog rejection at `1:1`, EOF
/// shapes, mismatched ends): the positioned shape must not be pre-empted
/// by the file-level one.
pub(super) fn parse_all_mxml(
    source: &Source,
    text: &str,
) -> Result<ash_mxml::dom::Document, CompileError> {
    match ash_mxml::parser::parse_all(text) {
        Ok(doc) => Ok(doc),
        Err(errors) => {
            let path = embed::display_path(source);
            let first = text.lines().next().unwrap_or("");
            let lines: Vec<&str> = text.lines().collect();
            let excerpt = |line: u32| {
                lines
                    .get(line.saturating_sub(1) as usize)
                    .copied()
                    .unwrap_or("")
            };
            let blocks: Vec<DiagnosticBlock> = errors
                .iter()
                .map(|error| {
                    use ash_mxml::parser::ParseError;
                    let message = error.to_string();
                    let block = match error {
                        // Xerces `ContentIllegalInProlog` carries this as a
                        // structured error key, not as a substring to match
                        // (`XMLDocumentScannerMMImpl.java:879`).
                        ParseError::PrologContent => DiagnosticBlock::asc_block(
                            &path,
                            1,
                            1,
                            "Content is not allowed in prolog.",
                            first,
                        ),
                        // CompilerMessage log shape (`col: N:`): the
                        // reserved-PI remap, trailing markup after the
                        // root element, and colon-flagged scanner fatals.
                        ParseError::WhitespaceBeforePi { line, col }
                        | ParseError::TrailingContent { line, col }
                        | ParseError::ScannerError {
                            line,
                            col,
                            colon: true,
                            ..
                        } => DiagnosticBlock::embed_block(
                            &path,
                            *line,
                            Some(*col),
                            message,
                            excerpt(*line),
                        ),
                        ParseError::MismatchedEnd { line, col, .. } if *line > 0 => {
                            DiagnosticBlock::asc_block(&path, *line, *col, message, excerpt(*line))
                        }
                        ParseError::ConflictingLanguageNamespace { line, col, .. }
                        | ParseError::InlineSecondRoot { line, col, .. }
                        | ParseError::EmptyDocument { line, col }
                        | ParseError::InvalidToken { line, col, .. }
                        | ParseError::TrailingText { line, col }
                        | ParseError::UnexpectedElementAt { line, col, .. }
                        // Xerces scanner fatals on the logError shape:
                        // the SAX locator position rides the error.
                        | ParseError::ScannerError {
                            line,
                            col,
                            colon: false,
                            ..
                        } => DiagnosticBlock::asc_block(&path, *line, *col, message, excerpt(*line)),
                        ParseError::PrematureEndOfFile => {
                            DiagnosticBlock::asc_block(&path, 1, 1, message, excerpt(1))
                        }
                        ParseError::ClassNameInvalid { line }
                        | ParseError::ClassNameSpecifiedMoreThanOnce { line }
                        | ParseError::DefinitionNameRequired { line }
                        | ParseError::VectorTypeRequired { line }
                        | ParseError::BindingInDeclarations { line, .. }
                        | ParseError::StateNameRequired { line } => DiagnosticBlock::generic(
                            &path,
                            i32::try_from(*line).unwrap_or(i32::MAX),
                            false,
                            message,
                            &lines,
                        ),
                        _ => DiagnosticBlock::file_error(&path, message),
                    };
                    block.with_code(ReportedCode::MxmlParse)
                })
                .collect();
            let (body, records) = join_blocks(&blocks);
            Err(CompileError::ReportedDiagnostics {
                source: source.name.clone(),
                body,
                errors: blocks.len(),
                records,
            })
        }
    }
}

/// Unprefixed root attribute value (`preloader="…"`), if present.
pub(super) fn mxml_root_attr(doc: &ash_mxml::dom::Document, local: &str) -> Option<String> {
    use ash_mxml::dom::Node;
    let (Node::Application { attributes, .. }
    | Node::Component { attributes, .. }
    | Node::Anonymous { attributes, .. }) = &doc.root
    else {
        return None;
    };
    attributes
        .iter()
        .find(|attr| attr.name == local)
        .map(|attr| attr.value.clone())
}

/// Harvest root attributes the loader `info()` needs: the custom
/// `preloader` class plus the application-default attributes
/// (`applicationDPI`, `backgroundColor`, …), into unit context.
pub(super) fn harvest_root_attrs(
    unit: &mut ash_resolve::CompilationUnit,
    doc: &ash_mxml::dom::Document,
    embed_base: Option<&str>,
) {
    if let Some(preloader) = mxml_root_attr(doc, "preloader") {
        unit.context.set("mxml.preloader", preloader);
    }
    if let Some(dpi) = mxml_root_attr(doc, "runtimeDPIProvider") {
        unit.context.set("mxml.runtimeDPIProvider", dpi);
    }
    // Application-default `info()` entries ride loader roots only.
    if !matches!(
        mxml_root_local(doc).as_deref(),
        Some("Application" | "Module")
    ) {
        return;
    }
    for name in [
        "applicationDPI",
        "backgroundColor",
        "currentState",
        "frameRate",
        "height",
        "layout",
        "maxHeight",
        "maxWidth",
        "minHeight",
        "minWidth",
        "styleName",
        "width",
    ] {
        if let Some(value) = mxml_root_attr(doc, name) {
            unit.context.set(format!("mxml.default.{name}"), value);
        }
    }
    // Class-valued `splashScreenImage` (the `codegenImports` arm,
    // `PreLink.java:2088-2094`): only a plain class name takes the
    // import/info-class arm; an `@Embed(…)` value takes the embed-var
    // arm (`DocumentBuilder.generateLoaderInfo`,
    // `DocumentBuilder.java:1304-1324`): the carrier var lands on the
    // generated loader class and `info()` names it.
    if let Some(splash) = mxml_root_attr(doc, "splashScreenImage") {
        if is_plain_class_name(&splash) {
            unit.context.set("mxml.splashScreenImage", splash);
        } else if let Some(carrier) = ash_mxml::r#gen::parse_splash_embed(&splash, embed_base) {
            unit.context
                .set("mxml.splashScreenImage.embedName", carrier.prop.clone());
            unit.context.set(
                "mxml.splashScreenImage.embedVar",
                carrier.codegen_embed_var(),
            );
        }
    }
}

/// True for a plain dotted/colon class name (no embed expression,
/// binding, or whitespace).
fn is_plain_class_name(value: &str) -> bool {
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':'))
}

/// Absolute lexical path of a file-backed source (the reference's
/// `File.getAbsolutePath` for embed `_file` params); inline sources
/// and missing paths yield `None`.
pub(super) fn absolute_source_path(source: &Source) -> Option<String> {
    let path = source.file_path.clone().or_else(|| {
        let candidate = std::path::PathBuf::from(&source.name);
        let exists = candidate.exists();
        // Slice 10: inline-source cwd corner — record the
        // existence probe so warm restores re-verify it.
        record_path_exists(&candidate, exists);
        exists.then_some(candidate)
    })?;
    let absolute = std::path::absolute(&path).ok()?;
    Some(absolute.to_string_lossy().into_owned())
}

/// Render a generator failure from `generate`: validation errors keep
/// the multi-diagnostic block; positioned single-diagnostic gen errors
/// render like validation errors (`{path}(line): Error:` + excerpt);
/// the rest keep the stage-failure shape.
pub(super) fn generate_error(
    source: &Source,
    text: &str,
    err: ash_mxml::r#gen::GenError,
) -> CompileError {
    match err {
        ash_mxml::r#gen::GenError::Validation { errors } => {
            super::super::mxml_model::render_validation_errors(source, text, &errors)
        }
        // `WrongMXMLNamespace` is logged file-level in `parseMXML`
        // (`InterfaceCompiler.java:667-678` via `ThreadLocalToolkit.log`).
        ref wrong @ ash_mxml::r#gen::GenError::WrongMxmlNamespace { .. } => {
            let (body, records) = join_blocks(&[DiagnosticBlock::file_error(
                &embed::display_path(source),
                wrong.to_string(),
            )
            .with_code(ReportedCode::MxmlParse)]);
            CompileError::ReportedDiagnostics {
                source: source.name.clone(),
                body,
                errors: 1,
                records,
            }
        }
        err => {
            // Xerces `ContentIllegalInProlog` is carried as a structured
            // variant, so the CLI need not match its rendered text.
            let prolog = matches!(
                &err,
                ash_mxml::r#gen::GenError::Parse(ash_mxml::parser::ParseError::PrologContent)
            );
            let positioned = match &err {
                ash_mxml::r#gen::GenError::InvalidIdentifier { line, .. }
                | ash_mxml::r#gen::GenError::IdentifierUsedMoreThanOnce { line, .. }
                | ash_mxml::r#gen::GenError::IdentifierMatchesClassName { line, .. }
                | ash_mxml::r#gen::GenError::InvalidOverrideDeclaration { line }
                | ash_mxml::r#gen::GenError::NestedDeclaration { line, .. } => {
                    Some(ash_mxml::r#gen::ValidationError {
                        line: *line,
                        message: err.to_string(),
                    })
                }
                _ => None,
            };
            match positioned {
                Some(error) => {
                    super::super::mxml_model::render_validation_errors(source, text, &[error])
                }
                None if prolog => super::super::fail_kind(
                    source,
                    Stage::Generate,
                    err.to_string(),
                    ash_resolve::SubCompilerFailureKind::PrologRejected,
                ),
                None => super::super::fail(source, Stage::Generate, err.to_string()),
            }
        }
    }
}

/// `InterfaceCompiler.preprocess` (`InterfaceCompiler.java:223-232`):
/// the file stem must be a legal AS class name.
pub(super) fn check_component_name(source: &Source) -> Result<(), CompileError> {
    let short = short_name(&source.name);
    if !ash_mxml::r#gen::is_valid_identifier(&short) {
        let (body, records) = join_blocks(&[DiagnosticBlock::file_error(
            &embed::display_path(source),
            format!(
                "Invalid component name '{short}': component name must be legal ActionScript class name."
            ),
        )
        .with_code(ReportedCode::MxmlParse)]);
        return Err(CompileError::ReportedDiagnostics {
            source: source.name.clone(),
            body,
            errors: 1,
            records,
        });
    }
    Ok(())
}

/// `Source.getShortName`: the file basename minus its last extension.
fn short_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rfind('.') {
        Some(0) | None => base.to_string(),
        Some(index) => base[..index].to_string(),
    }
}
