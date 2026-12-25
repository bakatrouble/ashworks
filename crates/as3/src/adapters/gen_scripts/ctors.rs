//! Multiple-constructor diagnostics for generated documents.

use super::super::embed;
use super::{GeneratedScriptInput, ScriptSegment};
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

pub(super) fn multiple_constructor_blocks(
    input: &GeneratedScriptInput<'_>,
    segments: &[ScriptSegment],
) -> Option<Vec<DiagnosticBlock>> {
    use ash_asc_parser::ast::{PackageItem, StmtKind};
    let mut blocks = Vec::new();
    let path = embed::display_path(input.source);
    let lines: Vec<&str> = input.text.lines().collect();
    for pkg in &input.program.packages {
        for item in &pkg.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            let StmtKind::Class(class) = &stmt.as_ref().kind else {
                continue;
            };
            let mut seen_constructor = false;
            for member in &class.members {
                let StmtKind::Function(f) = &member.kind else {
                    continue;
                };
                if f.name.as_deref() != Some(class.name.as_str()) {
                    continue;
                }
                if !seen_constructor {
                    seen_constructor = true;
                    continue;
                }
                let gen_line =
                    usize::try_from(f.name_span.unwrap_or(f.span).line).unwrap_or(usize::MAX);
                let Some(segment) = segments
                    .iter()
                    .find(|s| gen_line >= s.gen_start && gen_line < s.gen_start + s.lines)
                else {
                    continue;
                };
                let mxml_line = segment.mxml_start
                    + u32::try_from(gen_line - segment.gen_start).unwrap_or(u32::MAX);
                // Flex `CompilerMessage` formatting (single space),
                // unlike the two-space ASC diagnostic format.
                blocks.push(
                    DiagnosticBlock::generic(
                        &path,
                        i32::try_from(mxml_line).unwrap_or(i32::MAX),
                        false,
                        "Multiple constructor definitions found. Constructor may not be defined in <Script/> code.",
                        &lines,
                    )
                    .with_code(ReportedCode::GeneratedCode),
                );
            }
        }
    }
    (!blocks.is_empty()).then_some(blocks)
}
