//! External `<fx:XML source="…">` resolution (`SyntaxAnalyzer.
//! analyze(XMLNode)` + `parseExternalXML`): the referenced file is
//! resolved against the MXML source's directory; a missing file,
//! an unreadable target, or ill-formed content each report at the
//! `fx:XML` element's line. Valid files keep their existing path.
//! `<fx:Model source="…">` payloads substitute the same way
//! (`SyntaxAnalyzer.analyze(ModelNode)`, `:180-238`): the parsed
//! external root replaces the model node's children before codegen.

use std::path::{Path, PathBuf};

use flex_mxml::dom::{Attribute, Document, Node};
use flex_mxml::r#gen::ValidationError;

use super::mxml_model::children_of;
use flex_resolve::Source;

/// Validate every `<fx:XML source="…">`, `<fx:Model source="…">` and
/// primitive `source="…"` in the document (`SyntaxAnalyzer.analyze`
/// for XMLNode/ModelNode/PrimitiveNode, `SyntaxAnalyzer.java:
/// 180-280,633-669`). Returns `(errors, warnings)`; warnings are
/// `(line, message)` pairs the caller routes to unit diagnostics.
pub fn validate_external_xml(
    source: &Source,
    doc: &Document,
) -> (Vec<ValidationError>, Vec<(u32, String)>) {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    walk(source, &doc.root, &mut errors, &mut warnings);
    (errors, warnings)
}

fn source_attr(attributes: &[Attribute]) -> Option<&str> {
    attributes
        .iter()
        .find(|a| a.name == "source")
        .map(|a| a.value.as_str())
}

fn walk(
    source: &Source,
    node: &Node,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<(u32, String)>,
) {
    match node {
        Node::Xml {
            attributes,
            children,
            line,
        } => {
            if let Some(src) = source_attr(attributes) {
                // `IgnoreInlineXML` (`SyntaxAnalyzer.java:248-251`).
                if !children.is_empty() {
                    warnings.push((
                        *line,
                        "Ignoring inline XML because a source was specified.".to_string(),
                    ));
                }
                check_source(
                    source,
                    src,
                    *line,
                    "Problem finding external XML",
                    true,
                    errors,
                );
            }
        }
        Node::Model {
            attributes,
            children,
            line,
        } => {
            if let Some(src) = source_attr(attributes) {
                // `EmptyTagIfSourceSpecified` (`SyntaxAnalyzer.java:
                // 186-189`).
                if !children.is_empty() {
                    warnings.push((
                        *line,
                        "Tag must be empty if source attribute is specified.".to_string(),
                    ));
                }
                check_source(
                    source,
                    src,
                    *line,
                    "Problem finding external Model",
                    true,
                    errors,
                );
            }
        }
        Node::Primitive {
            kind: _,
            attributes,
            text,
            line,
        } => {
            if let Some(src) = source_attr(attributes) {
                // `IgnoreEmbeddedString` (`SyntaxAnalyzer.java:
                // 636-639`).
                if !text.trim().is_empty() {
                    warnings.push((
                        *line,
                        "Ignoring embedded string because a source file was defined.".to_string(),
                    ));
                }
                // Primitive payloads are plain text (`parseExternalFile`
                // reads them verbatim), never XML-parsed.
                check_source(
                    source,
                    src,
                    *line,
                    "Problem finding external file",
                    false,
                    errors,
                );
            }
        }
        _ => {}
    }
    for child in children_of(node) {
        walk(source, child, errors, warnings);
    }
}

fn check_source(
    source: &Source,
    src: &str,
    line: u32,
    not_found_prefix: &str,
    parse_as_xml: bool,
    errors: &mut Vec<ValidationError>,
) {
    // `CompileTimeAttributeBindingExpressionUnsupported`
    // (`SyntaxAnalyzer.java:117-120` and siblings).
    if flex_mxml::r#gen::is_binding_expression(src) {
        errors.push(ValidationError {
            line,
            message:
                "Data binding expressions not supported with attributes processed at compile time."
                    .to_string(),
        });
        return;
    }
    let candidate = resolve_candidate(source, src);
    let err = |message: String| ValidationError { line, message };
    if !candidate.exists() {
        errors.push(err(format!("{not_found_prefix}: {src}")));
        return;
    }
    if !parse_as_xml {
        return;
    }
    let display = display_candidate(&candidate);
    if candidate.is_dir() {
        errors.push(err(format!(
            "Problem parsing external XML: {display} - {display} (Is a directory)"
        )));
        return;
    }
    match std::fs::read_to_string(&candidate) {
        Ok(text) => {
            if let Some(problem) = flex_mxml::parser::xml_problem(&text) {
                errors.push(err(format!(
                    "Problem parsing external XML: {display} - (line {line}) {problem}"
                )));
            }
        }
        Err(error) => {
            let raw = error.to_string();
            let reason = raw.split(" (os error").next().unwrap_or(&raw);
            errors.push(err(format!(
                "Problem parsing external XML: {display} - {display} ({reason})"
            )));
        }
    }
}

/// Replace every `<fx:Model source="…">` node's children with the
/// parsed external root (`ModelNode.setSourceFile`,
/// `SyntaxAnalyzer.java:206-213`). Unreadable or ill-formed files
/// leave the node untouched (the reference reports them at analysis
/// time; generation keeps the inline shape).
pub(super) fn substitute_model_sources(source: &Source, doc: &mut flex_mxml::dom::Document) {
    fn walk(source: &Source, node: &mut Node) {
        // `PrimitiveNode.setSourceFile` (`SyntaxAnalyzer.java:
        // 661-665`): the external file's text replaces the inline
        // primitive body for codegen.
        if let Node::Primitive {
            attributes, text, ..
        } = node
            && let Some(attr) = attributes.iter().find(|a| a.name == "source")
            && !flex_mxml::r#gen::is_binding_expression(&attr.value)
            && let candidate = resolve_candidate(source, &attr.value)
            && let Ok(bytes) = std::fs::read(&candidate)
        {
            *text = flex_resolve::decode_source_text(&bytes);
        }
        if let Node::Model {
            attributes,
            children,
            ..
        } = node
        {
            let src = attributes
                .iter()
                .find(|a| a.name == "source")
                .map(|a| a.value.clone());
            if let Some(src) = src
                && !src.trim_start().starts_with('{')
                && let candidate = resolve_candidate(source, &src)
                && let Ok(text) = std::fs::read_to_string(&candidate)
                && let Ok(root) = flex_mxml::parser::parse_xml_fragment(&text)
            {
                *children = vec![root];
            }
        }
        if let Some(children) = children_mut(node) {
            for child in children {
                walk(source, child);
            }
        }
    }
    walk(source, &mut doc.root);
}

/// Mutable children of every node shape that carries them.
fn children_mut(node: &mut Node) -> Option<&mut Vec<Node>> {
    match node {
        Node::Application { children, .. }
        | Node::Component { children, .. }
        | Node::Anonymous { children, .. }
        | Node::Declarations { children, .. }
        | Node::State { children, .. }
        | Node::Array { children, .. }
        | Node::HttpService { children, .. }
        | Node::RemoteObject { children, .. }
        | Node::WebService { children, .. }
        | Node::Operation { children, .. }
        | Node::Method { children, .. }
        | Node::Arguments { children, .. }
        | Node::Model { children, .. }
        | Node::Xml { children, .. }
        | Node::XmlList { children, .. }
        | Node::Vector { children, .. }
        | Node::Library { children, .. }
        | Node::Definition { children, .. }
        | Node::Private { children, .. }
        | Node::DesignLayer { children, .. }
        | Node::Reparent { children, .. }
        | Node::InlineComponent { children, .. }
        | Node::Request { children, .. } => Some(children),
        _ => None,
    }
}

/// Resolve a `source` attribute against the MXML file's directory
/// (`unit.getSource().resolve(source)`).
fn resolve_candidate(source: &Source, src: &str) -> PathBuf {
    let path = PathBuf::from(src);
    if path.is_absolute() {
        return path;
    }
    match source.file_path.as_deref() {
        Some(file) => file.parent().map(|dir| dir.join(&path)).unwrap_or(path),
        None => path,
    }
}

/// Absolute, `.`-segment-free rendering of the resolved candidate —
/// the reference's `VirtualFile.getName()` shape (the harness masks
/// the workdir prefix).
pub(super) fn display_candidate(candidate: &Path) -> String {
    let absolute = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(candidate)
    };
    absolute
        .components()
        .filter(|part| !matches!(part, std::path::Component::CurDir))
        .collect::<PathBuf>()
        .to_string_lossy()
        .into_owned()
}
