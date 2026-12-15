//! `<fx:Script source="…"/>` validation (`MxmlCompiler` script includes).
//!
//! Java: `InterfaceCompiler.SyntaxTreeBuilder.analyze(ScriptNode)` rewrites
//! a `source` script to `include "file";` and the generated class compiles
//! through ASC, whose scanner pulls the fragment in. Errors inside the
//! fragment are reported by the MXML log adapter as
//! `{fragment-path}({line}):  Error: {msg}` (two spaces, no excerpt).
//!
//! The port's generated-AS3 path does not splice `source` fragments
//! (the generator drops the tag), so this pass reads and parses every
//! `source` script up front: a broken fragment fails at the same
//! position with the same headline. Valid fragments are common MXML
//! practice; their bodies are a noted gap of the emitter. Inline
//! `include "…"` directives inside script bodies do expand at
//! generate time (`gen_includes`, mirroring the ASC scanner).

use std::path::{Path, PathBuf};

use flex_mxml::dom::{Attribute, Document, Node};

use crate::{CompileError, Source};

/// Validate every `<fx:Script source="…"/>` fragment of `doc`.
pub(super) fn validate_script_sources(source: &Source, doc: &Document) -> Result<(), CompileError> {
    let base = base_dir(source);
    let mut blocks: Vec<String> = Vec::new();
    walk(&doc.root, &base, &mut blocks);
    if blocks.is_empty() {
        return Ok(());
    }
    Err(CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body: blocks.join("\n"),
        errors: blocks.len(),
    })
}

fn base_dir(source: &Source) -> PathBuf {
    source
        .file_path
        .as_deref()
        .or(Some(Path::new(&source.name)))
        .and_then(Path::parent)
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// One `{path}({line}):  Error: {msg}` block per syntax error in the
/// fragment (the reference prints no excerpt for included scripts).
fn walk(node: &Node, base: &Path, blocks: &mut Vec<String>) {
    match node {
        Node::Script {
            attributes, line, ..
        } => check_script(attributes, *line, base, blocks),
        Node::Application { children, .. }
        | Node::Component { children, .. }
        | Node::Anonymous { children, .. }
        | Node::Declarations { children }
        | Node::State { children, .. }
        | Node::Array { children, .. }
        | Node::Request { children, .. }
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
        | Node::InlineComponent { children, .. } => {
            for child in children {
                walk(child, base, blocks);
            }
        }
        _ => {}
    }
}

fn check_script(
    attributes: &[Attribute],
    include_line: u32,
    base: &Path,
    blocks: &mut Vec<String>,
) {
    let Some(attr) = attributes.iter().find(|a| a.name == "source") else {
        return;
    };
    let path = {
        let raw = Path::new(&attr.value);
        if raw.is_absolute() {
            raw.to_path_buf()
        } else {
            base.join(raw)
        }
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let text = crate::decode_source_text(&bytes);
    // The reference turns the tag into `include "file";` inside the
    // generated class body, so the fragment parses in member context and
    // positions map onto the include site (`include_line`).
    let wrapped = format!("package {{\npublic class __Inc {{\n{text}\n}}\n}}\n");
    let Err(errors) = asc_frontend::parser::parse_all(&wrapped) else {
        return;
    };
    let shown = display(&path);
    for error in errors {
        if error.line < 3 {
            continue;
        }
        let line = include_line + (error.line - 3);
        blocks.push(format!("{shown}({line}):  Error: {}\n", error.message));
    }
}

/// Absolute, `.`-segment-free display path (reference prints absolute
/// fragment paths; the runner normalizes the workdir).
fn display(path: &Path) -> String {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    absolute
        .components()
        .filter(|part| !matches!(part, std::path::Component::CurDir))
        .collect::<PathBuf>()
        .to_string_lossy()
        .into_owned()
}
