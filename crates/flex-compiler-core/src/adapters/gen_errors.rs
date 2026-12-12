//! Generated-code parse errors (`generate` stage): the reference ASC
//! pass over the generated class reports diagnostics remapped to MXML
//! source lines (`{path}({line}):  Error: {msg}` + excerpt, no column),
//! e.g. a nested `<![CDATA[` opener inside a Script body surfaces at
//! the Script body's MXML line (`mu-mxml-cdata-open`).

use flex_mxml::dom::Node;

use super::{embed, fail, report};
use crate::{CompileError, Source, Stage};

/// Parse generated AS3; on failure remap the first diagnostic to its
/// MXML line when it lands inside a Script embed (or the line map),
/// else keep the stage-failure shape.
pub(crate) fn parse_generated(
    source: &Source,
    text: &str,
    generated: &flex_mxml::r#gen::Generated,
) -> Result<asc_frontend::ast::Program, CompileError> {
    match asc_frontend::parser::parse(&generated.code) {
        Ok(program) => Ok(program),
        Err(err) => Err(match remap_line(text, generated, err.line) {
            Some(mxml_line) => {
                let path = embed::display_path(source);
                let lines: Vec<&str> = text.lines().collect();
                let body = report::error_line(
                    &path,
                    i32::try_from(mxml_line).unwrap_or(i32::MAX),
                    &err.message,
                    &lines,
                );
                CompileError::ReportedDiagnostics {
                    source: source.name.clone(),
                    body,
                    errors: 1,
                }
            }
            None => fail(source, Stage::Generate, err.to_string()),
        }),
    }
}

/// Generated-line → MXML-line map for `DebugLine`/`DebugLocal` emission
/// (index 0 unused): the generator line map (non-compile-only entries
/// with a real MXML line) plus Script-embed segments by verbatim search,
/// mirroring [`remap_line`]. Unmapped generated lines stay `None` (the
/// reference emits no debug line for internal generated code).
pub(crate) fn debug_line_map(
    text: &str,
    generated: &flex_mxml::r#gen::Generated,
) -> Vec<Option<u32>> {
    let mut map = vec![None; generated.code.matches('\n').count() + 2];
    let fill = |map: &mut Vec<Option<u32>>, gen_line: usize, gen_lines: usize, mxml_line: usize| {
        for i in 0..gen_lines {
            if let Some(slot) = map.get_mut(gen_line + i) {
                *slot = u32::try_from(mxml_line + i).ok();
            }
        }
    };
    for mapping in &generated.line_map {
        if mapping.compile_only || mapping.mxml_line == 0 {
            continue;
        }
        fill(
            &mut map,
            mapping.gen_line,
            mapping.gen_lines,
            mapping.mxml_line,
        );
    }
    if let Ok(doc) = flex_mxml::parser::parse(text) {
        let mut scripts = Vec::new();
        collect_scripts(&doc.root, &mut scripts);
        for (body, tag_line) in scripts {
            let Some(offset) = generated.code.find(&body) else {
                continue;
            };
            let gen_start = generated.code[..offset]
                .bytes()
                .filter(|&b| b == b'\n')
                .count()
                + 1;
            fill(
                &mut map,
                gen_start,
                body.split('\n').count(),
                usize::try_from(tag_line).unwrap_or(0),
            );
        }
    }
    map
}

/// Generated line → MXML line: the emitter line map when present, else
/// the Script embed containing the line (Script bodies embed verbatim;
/// body segment `i` sits on MXML line `script tag line + i`).
fn remap_line(text: &str, generated: &flex_mxml::r#gen::Generated, gen_line: u32) -> Option<u32> {
    let gen_line = usize::try_from(gen_line).ok()?;
    for mapping in &generated.line_map {
        if gen_line >= mapping.gen_line && gen_line < mapping.gen_line + mapping.gen_lines {
            let offset = gen_line - mapping.gen_line;
            return u32::try_from(mapping.mxml_line + offset).ok();
        }
    }
    let doc = flex_mxml::parser::parse(text).ok()?;
    let mut scripts = Vec::new();
    collect_scripts(&doc.root, &mut scripts);
    for (body, tag_line) in scripts {
        let Some(offset) = generated.code.find(&body) else {
            continue;
        };
        let gen_start = generated.code[..offset]
            .bytes()
            .filter(|&b| b == b'\n')
            .count()
            + 1;
        let segments = body.split('\n').count();
        if gen_line >= gen_start && gen_line < gen_start + segments {
            return u32::try_from(usize::try_from(tag_line).ok()? + (gen_line - gen_start)).ok();
        }
    }
    None
}

/// Every `Node::Script` body with its tag line, in document order.
fn collect_scripts(node: &Node, out: &mut Vec<(String, u32)>) {
    match node {
        Node::Script { text, line, .. } => out.push((text.clone(), *line)),
        Node::Application { children, .. }
        | Node::Component { children, .. }
        | Node::Anonymous { children, .. }
        | Node::Declarations { children }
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
        | Node::Library { children }
        | Node::Definition { children, .. }
        | Node::Private { children }
        | Node::DesignLayer { children, .. }
        | Node::Reparent { children, .. }
        | Node::InlineComponent { children, .. }
        | Node::Request { children } => {
            for child in children {
                collect_scripts(child, out);
            }
        }
        Node::Style { .. }
        | Node::Metadata { .. }
        | Node::Primitive { .. }
        | Node::Binding { .. }
        | Node::Text(_) => {}
    }
}
