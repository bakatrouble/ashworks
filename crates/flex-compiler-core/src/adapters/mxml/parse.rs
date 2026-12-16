//! MXML document parsing with element-level recovery (extracted from
//! the `MxmlAdapter` module so the adapter stays under the line cap).

use super::super::embed;
use crate::{CompileError, Source, Stage};

/// Parse MXML with element-level recovery (`parse_all`): every sibling
/// error is reported in reference order; blocks use the file-level
/// `{path}: Error: {msg}` shape unless the variant carries a position,
/// which renders the reference block (prolog rejection at `1:1`, EOF
/// shapes, mismatched ends): the positioned shape must not be pre-empted
/// by the file-level one.
pub(super) fn parse_all_mxml(
    source: &Source,
    text: &str,
) -> Result<flex_mxml::dom::Document, CompileError> {
    match flex_mxml::parser::parse_all(text) {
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
            let blocks: Vec<String> = errors
                .iter()
                .map(|error| {
                    use flex_mxml::parser::ParseError;
                    let message = error.to_string();
                    match error {
                        // Xerces `ContentIllegalInProlog` carries this as a
                        // structured error key, not as a substring to match
                        // (`XMLDocumentScannerMMImpl.java:879`).
                        ParseError::PrologContent => {
                            format!(
                                "{path}(1): col: 1 Error: Content is not allowed in prolog.\n\n{first}\n^\n"
                            )
                        }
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
                        } => super::super::report::embed_block(
                            &path,
                            *line,
                            Some(*col),
                            &message,
                            excerpt(*line),
                        ),
                        ParseError::MismatchedEnd { line, col, .. } if *line > 0 => {
                            super::super::report::asc_block(
                                &path,
                                *line,
                                *col,
                                &message,
                                excerpt(*line),
                            )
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
                        } => super::super::report::asc_block(
                            &path,
                            *line,
                            *col,
                            &message,
                            excerpt(*line),
                        ),
                        ParseError::PrematureEndOfFile => {
                            super::super::report::asc_block(&path, 1, 1, &message, excerpt(1))
                        }
                        ParseError::ClassNameInvalid { line }
                        | ParseError::ClassNameSpecifiedMoreThanOnce { line }
                        | ParseError::DefinitionNameRequired { line }
                        | ParseError::VectorTypeRequired { line }
                        | ParseError::BindingInDeclarations { line, .. }
                        | ParseError::StateNameRequired { line } => {
                            super::super::report::generic(&path, i32::try_from(*line).unwrap_or(i32::MAX), false, &message, &lines)
                        }
                        _ => format!("{path}: Error: {error}\n"),
                    }
                })
                .collect();
            Err(CompileError::ReportedDiagnostics {
                source: source.name.clone(),
                body: super::super::report::join_blocks(&blocks),
                errors: blocks.len(),
            })
        }
    }
}

/// Unprefixed root attribute value (`preloader="…"`), if present.
pub(super) fn mxml_root_attr(doc: &flex_mxml::dom::Document, local: &str) -> Option<String> {
    use flex_mxml::dom::Node;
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
    unit: &mut crate::CompilationUnit,
    doc: &flex_mxml::dom::Document,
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
        crate::adapters::mxml_model::mxml_root_local(doc).as_deref(),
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
        } else if let Some(carrier) = flex_mxml::r#gen::parse_splash_embed(&splash, embed_base) {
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
        crate::resolve::probe::record_path_exists(&candidate, exists);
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
    err: flex_mxml::r#gen::GenError,
) -> CompileError {
    match err {
        flex_mxml::r#gen::GenError::Validation { errors } => {
            super::super::mxml_model::render_validation_errors(source, text, &errors)
        }
        // `WrongMXMLNamespace` is logged file-level in `parseMXML`
        // (`InterfaceCompiler.java:667-678` via `ThreadLocalToolkit.log`).
        ref wrong @ flex_mxml::r#gen::GenError::WrongMxmlNamespace { .. } => {
            CompileError::ReportedDiagnostics {
                source: source.name.clone(),
                body: super::super::report::file_error(
                    &embed::display_path(source),
                    &wrong.to_string(),
                ),
                errors: 1,
            }
        }
        err => {
            // Xerces `ContentIllegalInProlog` is carried as a structured
            // variant, so the CLI need not match its rendered text.
            let prolog = matches!(
                &err,
                flex_mxml::r#gen::GenError::Parse(flex_mxml::parser::ParseError::PrologContent)
            );
            let positioned = match &err {
                flex_mxml::r#gen::GenError::InvalidIdentifier { line, .. }
                | flex_mxml::r#gen::GenError::IdentifierUsedMoreThanOnce { line, .. }
                | flex_mxml::r#gen::GenError::IdentifierMatchesClassName { line, .. }
                | flex_mxml::r#gen::GenError::InvalidOverrideDeclaration { line }
                | flex_mxml::r#gen::GenError::NestedDeclaration { line, .. } => {
                    Some(flex_mxml::r#gen::ValidationError {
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
                    crate::SubCompilerFailureKind::PrologRejected,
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
    if !flex_mxml::r#gen::is_valid_identifier(&short) {
        return Err(CompileError::ReportedDiagnostics {
            source: source.name.clone(),
            body: super::super::report::file_error(
                &embed::display_path(source),
                &format!(
                    "Invalid component name '{short}': component name must be legal ActionScript class name."
                ),
            ),
            errors: 1,
        });
    }
    Ok(())
}

/// Seed source-path import classes into the definition census
/// (the reference resolves them through `SourcePath.findFile`,
/// `SourcePath.java:146-163`): generated-Script analysis and
/// binding chain typing consult the census, so an unseeded
/// sibling class would read as undefined.
///
/// Wildcard imports (`import pkg.*;`) seed the same way over the
/// names the document actually mentions (identifier tokens in
/// the text — the same set `collect_import_views` expands):
/// `SourcePath.findFile` per `pkg.<Name>` candidate, mirroring
/// the type table's wildcard resolution (`CompilerAPI.java:3387-3410`
/// `hasPackage`/`hasDefinition`). SWC/package classes already in
/// the census keep their seeded row; only source-path hits define.
pub(super) fn seed_source_path_imports(
    doc: &flex_mxml::dom::Document,
    text: &str,
    symbols: &mut crate::SymbolTable,
    source_path: Option<&crate::SourcePath>,
) {
    let Some(source_path) = source_path else {
        return;
    };
    let imports = super::super::mxml_model::script_imports(doc);
    let mut referenced: Option<std::collections::HashSet<String>> = None;
    for import in &imports {
        if crate::resolve::is_wildcard_spec(import) {
            let Some(package) = import
                .strip_suffix(".*")
                .or_else(|| import.strip_suffix(":*"))
            else {
                continue;
            };
            let names = referenced
                .get_or_insert_with(|| super::super::mxml_service_meta::referenced_idents(text));
            for short in names.iter() {
                let qname = if package.is_empty() {
                    short.clone()
                } else {
                    format!("{package}.{short}")
                };
                if symbols.lookup(&qname).is_none()
                    && let Ok(Some(file)) = source_path.find_file(&qname)
                {
                    symbols.define(&qname, &file.to_string_lossy());
                }
            }
            continue;
        }
        if symbols.lookup(import).is_some() {
            continue;
        }
        if let Ok(Some(file)) = source_path.find_file(import) {
            symbols.define(import, &file.to_string_lossy());
        }
    }
}

/// `Source.getShortName`: the file basename minus its last extension.
fn short_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rfind('.') {
        Some(0) | None => base.to_string(),
        Some(index) => base[..index].to_string(),
    }
}
