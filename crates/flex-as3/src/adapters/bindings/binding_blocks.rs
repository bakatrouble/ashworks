//! Binding error-block assembly and warning stashing, split from
//! `mod.rs` for the 400-line layout cap.

use std::collections::HashMap;

use asc_frontend::diag::AscCode;

use super::chain;
use super::report;
use super::{Binding, normalized_expr, text, wrapper_index};

/// Per-attribute-binding error blocks in file order: syntax
/// diagnostics, then undefined-property (1120) blocks, then the
/// chain-typing (1119) block. Resolver diagnostics arrive in
/// wrapper-position order and are regrouped by binding.
#[allow(
    clippy::too_many_arguments,
    reason = "threaded binding context (path/lines, bindings/syntax, resolution/wrappers, typing probe)"
)]
pub(crate) fn attribute_binding_blocks(
    path: &str,
    lines: &[&str],
    bindings: &[Binding],
    syntax: &[Vec<(u32, String)>],
    resolution: &asc_frontend::semantics::Resolution,
    wrapper_for: &[Option<usize>],
    typing_error: &dyn Fn(&str) -> Option<String>,
) -> Vec<String> {
    let mut per_binding: Vec<Vec<&str>> = vec![Vec::new(); bindings.len()];
    for diag in resolution.errors() {
        // `kError_UnfoundProperty` (1120, `ErrorConstants.java:113/318`),
        // carried on the diagnostic by the resolver emission site.
        if diag.code != AscCode::UnfoundProperty {
            continue;
        }
        if let Some(index) = wrapper_index(&diag.path)
            && wrapper_for.get(index).is_some_and(Option::is_some)
        {
            per_binding[index].push(diag.message.as_str());
        }
    }
    let mut blocks = Vec::new();
    for (index, binding) in bindings.iter().enumerate() {
        if !syntax[index].is_empty() {
            for (line, message) in &syntax[index] {
                let line = i32::try_from(*line).unwrap_or(i32::MAX);
                blocks.push(report::error_line(path, line, message, lines));
            }
            continue;
        }
        for message in &per_binding[index] {
            let line = i32::try_from(binding.line).unwrap_or(i32::MAX);
            blocks.push(report::error_line(path, line, message, lines));
        }
        if let Some(message) = typing_error(&binding.expr) {
            let line = i32::try_from(binding.line).unwrap_or(i32::MAX);
            blocks.push(report::error_line(path, line, &message, lines));
        }
    }
    blocks
}

/// Stash rendered binding-warning blocks on the unit context
/// (NUL-joined: blocks never contain NUL) for `generate` to append
/// after the generated-Script lint pass.
pub(crate) fn stash_binding_warnings(unit: &mut flex_resolve::CompilationUnit, blocks: &[String]) {
    if !blocks.is_empty() {
        unit.context.set("mxml.binding_warnings", blocks.join("\0"));
    }
}

/// Chain-typing error blocks for `<fx:Binding>` sources and
/// destinations (both one-way and two-way destinations are
/// assignment targets in the generated binding functions).
#[allow(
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
    tables: &flex_resolve::resolve::AbcMemberTables<'_>,
    cache: &flex_resolve::resolve::AbcCache,
) -> Vec<String> {
    let mut blocks = Vec::new();
    for fx in text::scrape_fx_bindings(text) {
        for expr in [&fx.source, &fx.destination] {
            let Some(parsed) = chain::parse_chain(&normalized_expr(expr)) else {
                continue;
            };
            let root_type = chain::root_type_of(&parsed.root, vars, imports, id_classes);
            if let Some(message) =
                chain::chain_typing_error(&parsed, root_type.as_deref(), tables, cache)
            {
                let line = i32::try_from(fx.line).unwrap_or(i32::MAX);
                blocks.push(report::error_line(path, line, &message, lines));
            }
        }
    }
    blocks
}
