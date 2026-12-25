//! Binding error-block assembly and warning stashing, split from
//! `mod.rs` for the 400-line layout cap.

use std::collections::HashMap;

use super::chain;
use super::{Binding, normalized_expr, text, wrapper_index};
use ash_asc_parser::diag::AscCode;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

/// Code id for a binding diagnostic: the ASC code when the source
/// stamped one, else the binding family.
pub(crate) fn binding_code(code: AscCode) -> String {
    if code == AscCode::Uncoded {
        ReportedCode::Binding.as_str().to_string()
    } else {
        code.as_str().to_string()
    }
}

/// Per-attribute-binding error blocks in file order: syntax
/// diagnostics, then undefined-property (1120) blocks, then the
/// chain-typing (1119) block. Resolver diagnostics arrive in
/// wrapper-position order and are regrouped by binding.
pub(crate) fn attribute_binding_blocks(
    path: &str,
    lines: &[&str],
    bindings: &[Binding],
    syntax: &[Vec<super::syntax::BindingSyntax>],
    resolution: &ash_asc_semantics::semantics::Resolution,
    wrapper_for: &[Option<usize>],
    typing_error: &dyn Fn(&str) -> Option<(String, AscCode)>,
) -> Vec<DiagnosticBlock> {
    let mut per_binding: Vec<Vec<&ash_asc_semantics::semantics::Diagnostic>> =
        vec![Vec::new(); bindings.len()];
    for diag in resolution.errors() {
        // `kError_UnfoundProperty` (1120, `ErrorConstants.java:113/318`),
        // carried on the diagnostic by the resolver emission site.
        if diag.code != AscCode::UnfoundProperty {
            continue;
        }
        if let Some(index) = wrapper_index(&diag.path)
            && wrapper_for.get(index).is_some_and(Option::is_some)
        {
            per_binding[index].push(diag);
        }
    }
    let mut blocks = Vec::new();
    for (index, binding) in bindings.iter().enumerate() {
        if !syntax[index].is_empty() {
            for entry in &syntax[index] {
                let block = DiagnosticBlock::error_line(
                    path,
                    i32::try_from(entry.line).unwrap_or(i32::MAX),
                    &entry.message,
                    lines,
                )
                .with_code_id(Some(binding_code(entry.code)))
                .with_found(entry.found);
                blocks.push(block);
            }
            continue;
        }
        for diag in &per_binding[index] {
            let line = i32::try_from(binding.line).unwrap_or(i32::MAX);
            blocks.push(
                DiagnosticBlock::error_line(path, line, &diag.message, lines)
                    .with_code_id(Some(binding_code(diag.code))),
            );
        }
        if let Some((message, code)) = typing_error(&binding.expr) {
            let line = i32::try_from(binding.line).unwrap_or(i32::MAX);
            blocks.push(
                DiagnosticBlock::error_line(path, line, &message, lines)
                    .with_code_id(Some(binding_code(code))),
            );
        }
    }
    blocks
}

/// Stash rendered binding-warning blocks on the unit context
/// (NUL-joined: blocks never contain NUL) for `generate` to append
/// after the generated-Script lint pass, together with their typed
/// records (JSON) so the printed unit diagnostics carry them.
pub(crate) fn stash_binding_warnings(
    unit: &mut ash_resolve::CompilationUnit,
    blocks: &[DiagnosticBlock],
) {
    if !blocks.is_empty() {
        let texts: Vec<String> = blocks.iter().map(DiagnosticBlock::render).collect();
        unit.context.set("mxml.binding_warnings", texts.join("\0"));
        let records: Vec<ash_resolve::ReportedRecord> =
            blocks.iter().map(|block| block.record().clone()).collect();
        if let Ok(encoded) = serde_json::to_string(&records) {
            unit.context.set("mxml.binding_warning_records", encoded);
        }
    }
}

/// Chain-typing error blocks for `<fx:Binding>` sources and
/// destinations (both one-way and two-way destinations are
/// assignment targets in the generated binding functions).
#[expect(
    clippy::too_many_arguments,
    reason = "threaded typing context (path/lines/text, vars/imports/id classes, member tables)"
)]
pub(crate) fn fx_typing_blocks(
    path: &str,
    lines: &[&str],
    text: &str,
    vars: &HashMap<String, chain::ScriptVar>,
    imports: &[String],
    id_classes: &HashMap<String, String>,
    tables: &ash_resolve::resolve::AbcMemberTables<'_>,
    cache: &ash_resolve::resolve::AbcCache,
) -> Vec<DiagnosticBlock> {
    let mut blocks = Vec::new();
    for fx in text::scrape_fx_bindings(text) {
        for expr in [&fx.source, &fx.destination] {
            let Some(parsed) = chain::parse_chain(&normalized_expr(expr)) else {
                continue;
            };
            let root_type = chain::root_type_of(&parsed.root, vars, imports, id_classes);
            if let Some((message, code)) =
                chain::chain_typing_error(&parsed, root_type.as_deref(), tables, cache)
            {
                let line = i32::try_from(fx.line).unwrap_or(i32::MAX);
                blocks.push(
                    DiagnosticBlock::error_line(path, line, &message, lines)
                        .with_code_id(Some(binding_code(code))),
                );
            }
        }
    }
    blocks
}
