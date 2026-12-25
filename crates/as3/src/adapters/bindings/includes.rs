//! Script-body loading for binding validation: `include "..."`
//! splicing and external `<Script source="...">` bodies.

use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::resolve::probe::record_path_exists;
use ash_resolve::{CompileError, ReportedCode, Source};

/// Splice `include "…"` targets into each inline Script body against
/// the MXML file's directory. A missing target fails with the
/// reference `Unable to open included file` diagnostic at its MXML
/// line (body-relative line plus the body's start line in `text`,
/// located by verbatim search with a forward cursor so identical
/// bodies keep their own occurrences).
pub(crate) fn expand_script_includes(
    source: &Source,
    text: &str,
    path: &str,
    lines: &[&str],
    bodies: &mut [String],
) -> Result<(), CompileError> {
    let on_disk = source.file_path.is_some() || {
        let candidate = std::path::Path::new(&source.name);
        let exists = candidate.exists();
        // Slice 10: inline-source cwd corner (see `absolute_source_path`).
        record_path_exists(candidate, exists);
        exists
    };
    let mut cursor = 0usize;
    for body in bodies.iter_mut() {
        let start_line = u32::try_from(text[cursor.min(text.len())..].find(body.as_str()).map_or(
            0,
            |rel| {
                cursor += rel + body.len();
                text[..cursor - body.len()].matches('\n').count()
            },
        ))
        .unwrap_or(u32::MAX)
            + 1;
        if on_disk {
            let missing: Vec<(u32, String)> =
                super::super::source_text::include_diagnostics(source, body)
                    .into_iter()
                    .filter(|(_, _, message)| message.starts_with("Unable to open included file"))
                    .map(|(line, _, message)| (line, message))
                    .collect();
            if !missing.is_empty() {
                let blocks: Vec<DiagnosticBlock> = missing
                    .iter()
                    .map(|(line, message)| {
                        DiagnosticBlock::error_line(
                            path,
                            i32::try_from(start_line + line - 1).unwrap_or(i32::MAX),
                            message,
                            lines,
                        )
                        .with_code(ReportedCode::MxmlScriptSource)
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
        *body = super::super::asc::expand_includes_mapped(source, body).0;
    }
    Ok(())
}

/// Load external `<Script source="...">` bodies relative to the MXML
/// file's directory. Returns `None` when any external is unresolvable
/// (in-memory sources have no directory; a missing/unreadable file):
/// its names are unknowable, so validation stays silent instead of
/// guessing.
pub(crate) fn load_external_scripts(source: &Source, externals: &[String]) -> Option<Vec<String>> {
    if externals.is_empty() {
        return Some(Vec::new());
    }
    let file_path = source.file_path.as_deref()?;
    let base_dir: &std::path::Path = file_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(|| std::path::Path::new("."), |p| p);
    let mut out = Vec::new();
    for relative in externals {
        let Ok(body) = std::fs::read_to_string(base_dir.join(relative)) else {
            return None;
        };
        out.push(body);
    }
    Some(out)
}
