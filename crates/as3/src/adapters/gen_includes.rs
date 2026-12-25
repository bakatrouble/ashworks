//! `include "file";` expansion over generated AS3 (MXML `generate`).
//!
//! Java: `InterfaceCompiler` splices `<fx:Script>` bodies verbatim into
//! the generated class, and the ASC parser expands `include` directives
//! while parsing that class (`Parser.java:4780-4828`: relative paths
//! resolve against the including file's path; a missing target is
//! `kError_Parser_UnableToOpenFile`, "Unable to open included file: %s.",
//! `ErrorConstants.java:279`). Inline `include` directives in script
//! bodies and `<fx:Script source="…"/>` rewrites both reach the parser
//! this way, so generated text gets the same textual splice (and the
//! same missing-target diagnostic, remapped to the MXML line) as plain
//! `.as` units — without the `.as` rightbrace cascade, which the
//! reference does not produce at generated member level (probed on
//! dmv `ODGTests`: the missing sibling reports only the open error).

use super::{asc, embed, gen_errors, source_text};
use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::{CompileError, ReportedCode, Source};

/// Generated code after include expansion, plus the splice map needed
/// to translate a parse error's expanded line back to generated lines.
pub(crate) struct ExpandedGenerated {
    pub(crate) code: String,
    segments: Vec<asc::IncludeSegment>,
}

impl ExpandedGenerated {
    /// Expanded-text line → original generated-code line: subtract the
    /// net newlines each outermost splice before `offset` added.
    #[must_use]
    pub(crate) fn original_line(&self, line: u32, offset: usize) -> u32 {
        let mut delta: u32 = 0;
        for (index, seg) in self.segments.iter().enumerate() {
            if seg.start + seg.len > offset || is_nested(&self.segments, index) {
                continue;
            }
            let text = self.code.get(seg.start..seg.start + seg.len).unwrap_or("");
            delta += u32::try_from(text.matches('\n').count()).unwrap_or(u32::MAX);
        }
        line.saturating_sub(delta).max(1)
    }
}

/// True when segment `index` lies strictly inside another segment
/// (nested splices: the outermost segment's length already includes
/// the nested content, so counting both would double-count lines).
fn is_nested(segments: &[asc::IncludeSegment], index: usize) -> bool {
    let seg = &segments[index];
    segments.iter().enumerate().any(|(other_index, other)| {
        other_index != index
            && other.start <= seg.start
            && other.start + other.len >= seg.start + seg.len
            && (other.start < seg.start || other.start + other.len > seg.start + seg.len)
    })
}

/// Expand `include` directives in the generated class text against
/// the MXML source file's directory. A missing target fails with the
/// reference diagnostic remapped to its MXML line (the ASC scan of
/// the generated unit reports it before any semantic cascade).
pub(crate) fn expand_generated_includes(
    source: &Source,
    text: &str,
    generated: &ash_mxml::r#gen::Generated,
) -> Result<ExpandedGenerated, CompileError> {
    let on_disk = source.file_path.is_some() || std::path::Path::new(&source.name).exists();
    if on_disk {
        let missing: Vec<(u32, String)> = source_text::include_diagnostics(source, &generated.code)
            .into_iter()
            .filter(|(_, _, message)| message.starts_with("Unable to open included file"))
            .map(|(line, _, message)| (line, message))
            .collect();
        if !missing.is_empty() {
            let path = embed::display_path(source);
            let lines: Vec<&str> = text.lines().collect();
            let blocks: Vec<DiagnosticBlock> = missing
                .iter()
                .map(|(gen_line, message)| {
                    let mxml_line =
                        gen_errors::remap_line(text, generated, *gen_line).unwrap_or(*gen_line);
                    DiagnosticBlock::error_line(
                        &path,
                        i32::try_from(mxml_line).unwrap_or(i32::MAX),
                        message,
                        &lines,
                    )
                    .with_code(ReportedCode::GeneratedCode)
                })
                .collect();
            let (body, records) = join_blocks(&blocks);
            return Err(CompileError::ReportedDiagnostics {
                source: source.name.clone(),
                body,
                errors: blocks.len(),
                records,
            });
        }
    }
    let (code, segments, _) = asc::expand_includes_mapped(source, &generated.code);
    Ok(ExpandedGenerated { code, segments })
}
