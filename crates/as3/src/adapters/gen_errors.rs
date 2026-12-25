//! Generated-code parse errors (`generate` stage): the reference ASC
//! pass over the generated class reports diagnostics remapped to MXML
//! source lines (`{path}({line}): Error: {msg}` + excerpt, no column),
//! e.g. a nested `<![CDATA[` opener inside a Script body surfaces at
//! the Script body's MXML line via the generated-code locator suffix
//! (`flex2/compiler/util/LocalLogger.java:571`, `checkPath`).

use ash_mxml::dom::Node;

use super::{embed, fail};
use ash_asc_parser::parser::define_parse::parse_script_body_all_with_defines;
use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::{CompileError, ReportedCode, Source, Stage};

/// Parse generated AS3 with statement-level recovery: the reference
/// ASC pass collects every syntax diagnostic (`Parser.java`
/// recovery via `skiperror`), remapping through the MXML log
/// adapter (`MxmlLogAdapter.java`). A diagnostic
/// landing outside every Script embed (generated boilerplate) keeps
/// the stage-failure shape when nothing remaps.
pub(crate) fn parse_generated(
    source: &Source,
    text: &str,
    generated: &ash_mxml::r#gen::Generated,
    defines: &[(String, String)],
) -> Result<ash_asc_parser::ast::Program, CompileError> {
    // The reference ASC pass expands `include` directives while
    // scanning the generated class (`Parser.java:4780-4828`), so script
    // bodies that include sibling files compile with the spliced text
    // (and a missing sibling reports the open error at its MXML line).
    let expanded = super::gen_includes::expand_generated_includes(source, text, generated)?;
    match ash_asc_parser::parser::parse_all_with_defines(&expanded.code, defines) {
        Ok(program) => Ok(program),
        Err(errors) => {
            // AST-mode fragment semantics first (the reference
            // default, `CompilerConfiguration.java:3132`): script
            // bodies parse per fragment (`AbstractGenerator.java:
            // 100-119` → `AbstractSyntaxTreeUtil.java:1221-1251`,
            // `Parser.parseDirectives` + `match(EOS)`), so fragment
            // EOF cascades stop at the fragment edge instead of the
            // generated wrapper closers. Skipped when includes were
            // spliced (fragment lines no longer map 1:1).
            if expanded.code == generated.code
                && let Some(blocks) = script_fragment_blocks(source, text, defines)
            {
                let (body, records) = join_blocks(&blocks);
                return Err(CompileError::ReportedDiagnostics {
                    source: source.name.clone(),
                    body,
                    errors: blocks.len(),
                    records,
                });
            }
            let path = embed::display_path(source);
            let lines: Vec<&str> = text.lines().collect();
            // Generated EOF sits at (or just past) the last generated
            // line: `expanded.original_line` can report either, so the
            // fallback triggers at the final line.
            let last_gen_line =
                u32::try_from(generated.code.matches('\n').count()).unwrap_or(u32::MAX);
            let mut blocks: Vec<DiagnosticBlock> = Vec::new();
            for err in &errors {
                let gen_line = expanded.original_line(err.line, err.offset);
                let mxml_line = remap_line(text, generated, gen_line).or_else(|| {
                    (gen_line >= last_gen_line)
                        .then(|| script_end_line(text, generated, gen_line))
                        .flatten()
                });
                if let Some(mxml_line) = mxml_line {
                    blocks.push(
                        DiagnosticBlock::error_line(
                            &path,
                            i32::try_from(mxml_line).unwrap_or(i32::MAX),
                            &err.message,
                            &lines,
                        )
                        .with_code(ReportedCode::GeneratedCode),
                    );
                }
            }
            if blocks.is_empty() {
                let err = &errors[0];
                return Err(fail(source, Stage::Generate, err.to_string()));
            }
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

/// Per-fragment syntax diagnostics in document order, remapped by
/// the fragment's tag-line offset (segment 0 sits on the tag line,
/// mirroring [`remap_line`]). `None` when every public fragment
/// parses clean. Bodies inside `<fx:Private>` never reach the
/// generated class (`MxmlScanner.java:300-313`), so they are skipped.
fn script_fragment_blocks(
    source: &Source,
    text: &str,
    defines: &[(String, String)],
) -> Option<Vec<DiagnosticBlock>> {
    let doc = ash_mxml::parser::parse(text).ok()?;
    let mut scripts = Vec::new();
    collect_scripts(&doc.root, &mut scripts, false);
    let path = embed::display_path(source);
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks: Vec<DiagnosticBlock> = Vec::new();
    for (body, tag_line, in_private) in &scripts {
        if *in_private {
            continue;
        }
        if let Err(errors) = parse_script_body_all_with_defines(body, defines) {
            for err in &errors {
                let mxml_line = tag_line + err.line.saturating_sub(1);
                blocks.push(
                    DiagnosticBlock::error_line(
                        &path,
                        i32::try_from(mxml_line).unwrap_or(i32::MAX),
                        &err.message,
                        &lines,
                    )
                    .with_code(ReportedCode::GeneratedCode),
                );
            }
        }
    }
    (!blocks.is_empty()).then_some(blocks)
}

/// MXML line at the end of the last Script embed starting at or
/// before `gen_line` (mirroring [`remap_line`]): the EOF-cascade
/// target when an unclosed Script brace swallows the closers.
fn script_end_line(
    text: &str,
    generated: &ash_mxml::r#gen::Generated,
    gen_line: u32,
) -> Option<u32> {
    let doc = ash_mxml::parser::parse(text).ok()?;
    let mut scripts = Vec::new();
    collect_scripts(&doc.root, &mut scripts, false);
    let mut end: Option<u32> = None;
    for (body, tag_line, _) in &scripts {
        let Some(offset) = generated.code.find(body.as_str()) else {
            continue;
        };
        let gen_start = generated.code[..offset]
            .bytes()
            .filter(|&b| b == b'\n')
            .count()
            + 1;
        if usize::try_from(gen_line).ok()? >= gen_start {
            let segments = body.split('\n').count();
            end = u32::try_from(usize::try_from(*tag_line).ok()? + segments - 1).ok();
        }
    }
    end
}

/// Generated-line → MXML-line map for `DebugLine`/`DebugLocal` emission
/// (index 0 unused): the generator line map (non-compile-only entries
/// with a real MXML line) plus Script-embed segments by verbatim search,
/// mirroring [`remap_line`]. Unmapped generated lines stay `None` (the
/// reference emits no debug line for internal generated code).
pub(crate) fn debug_line_map(
    text: &str,
    generated: &ash_mxml::r#gen::Generated,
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
    if let Ok(doc) = ash_mxml::parser::parse(text) {
        let mut scripts = Vec::new();
        collect_scripts(&doc.root, &mut scripts, false);
        for (body, tag_line, _) in scripts {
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
        fill_root_boilerplate(&mut map, text, &doc, generated);
    }
    map
}

/// Fallback for [`debug_line_map`]: map selected boilerplate regions to
/// the root tag close line. The reference attributes only these
/// generated lines to the root element: the class definition line
/// (`$init` entry flush) and the ctor `// properties` content lines
/// (root attributes and the content-factory assignment). The ctor
/// definition line itself stays unmapped (the reference ctor flushes
/// only the file at entry; its first line flush is the first
/// properties statement — bin-SDK ABC probe, cf. plain-AS ctors which
/// do flush their definition line). Factory lines now arrive mapped
/// from the generator line map; the `_<X>_c` factory pass below only
/// backfills lines the generator left unmapped (all-line mapping
/// covers the rest). All other boilerplate (super(), _document,
/// initialize, Array/StylesInit helpers, imports) stays unmapped.
fn fill_root_boilerplate(
    map: &mut [Option<u32>],
    text: &str,
    doc: &ash_mxml::dom::Document,
    generated: &ash_mxml::r#gen::Generated,
) {
    if let Some(root_line) = super::gen_root_line::root_tag_close_line(text, doc) {
        let lines: Vec<&str> = generated.code.lines().collect();
        let mut selected: Vec<usize> = Vec::new();
        let class_name = lines.iter().find_map(|l| {
            l.trim_start()
                .strip_prefix("public class ")
                .and_then(|rest| rest.split_whitespace().next())
                .filter(|name| !name.is_empty())
                .map(str::to_string)
        });
        // The class-definition line is the `$init` entry position
        // (reference `$init` flushes `DebugLine <root close>`).
        if let Some(idx) = class_name.as_ref().and_then(|n| {
            lines
                .iter()
                .position(|l| l.contains(&format!("public class {n}")))
        }) {
            selected.push(idx + 1);
        }
        let mut in_properties = false;
        let mut in_factory = false;
        let mut factory_ok = false;
        let mut brace_depth: i32 = 0;
        for (idx, l) in lines.iter().enumerate() {
            let ln = idx + 1;
            let trimmed = l.trim();
            if l.contains("// properties") {
                in_properties = true;
                continue;
            }
            if l.contains("// events") {
                in_properties = false;
                continue;
            }
            if in_properties && !trimmed.is_empty() && trimmed != "{" && trimmed != "}" {
                selected.push(ln);
            }
            let factory_def = l.contains("function ") && l.contains("_c()");
            if factory_def {
                in_factory = true;
                factory_ok = !l.contains("_Array");
                brace_depth = 0;
            }
            if in_factory {
                brace_depth += i32::try_from(l.chars().filter(|&c| c == '{').count()).unwrap_or(0);
                brace_depth -= i32::try_from(l.chars().filter(|&c| c == '}').count()).unwrap_or(0);
                let boilerplate = trimmed.starts_with("var temp")
                    || trimmed.starts_with("return")
                    || trimmed.contains("temp.document")
                    || trimmed.is_empty()
                    || trimmed == "{"
                    || trimmed == "}";
                if factory_ok && !boilerplate && !factory_def {
                    selected.push(ln);
                }
                if brace_depth <= 0 && l.contains('}') {
                    in_factory = false;
                    factory_ok = false;
                }
            }
        }
        for ln in selected {
            if let Some(slot) = map.get_mut(ln)
                && slot.is_none()
            {
                *slot = Some(root_line);
            }
        }
    }
}

/// Generated line → MXML line: the emitter line map when present, else
/// the Script embed containing the line (Script bodies embed verbatim;
/// body segment `i` sits on MXML line `script tag line + i`).
pub(crate) fn remap_line(
    text: &str,
    generated: &ash_mxml::r#gen::Generated,
    gen_line: u32,
) -> Option<u32> {
    let gen_line = usize::try_from(gen_line).ok()?;
    for mapping in &generated.line_map {
        if gen_line >= mapping.gen_line && gen_line < mapping.gen_line + mapping.gen_lines {
            let offset = gen_line - mapping.gen_line;
            return u32::try_from(mapping.mxml_line + offset).ok();
        }
    }
    let doc = ash_mxml::parser::parse(text).ok()?;
    let mut scripts = Vec::new();
    collect_scripts(&doc.root, &mut scripts, false);
    for (body, tag_line, _) in scripts {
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

/// Every `Node::Script` body with its tag line, in document order;
/// the third element marks bodies inside a `<fx:Private>` subtree
/// (the reference scanner ignores Private contents entirely,
/// `MxmlScanner.java:300-313`).
pub(crate) fn collect_scripts(node: &Node, out: &mut Vec<(String, u32, bool)>, in_private: bool) {
    match node {
        Node::Script { text, line, .. } => out.push((text.clone(), *line, in_private)),
        Node::Private { children, .. } => {
            for child in children {
                collect_scripts(child, out, true);
            }
        }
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
        | Node::DesignLayer { children, .. }
        | Node::Reparent { children, .. }
        | Node::InlineComponent { children, .. }
        | Node::Request { children, .. } => {
            for child in children {
                collect_scripts(child, out, in_private);
            }
        }
        Node::Style { .. }
        | Node::Metadata { .. }
        | Node::Primitive { .. }
        | Node::Binding { .. }
        | Node::Text(_) => {}
    }
}
