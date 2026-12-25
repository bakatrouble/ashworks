//! Multi-line `file(line): col:` rendering for `asc-frontend`
//! strict diagnostics (reference stderr blocks with excerpts + carets).

use std::path::Path;

use ash_as3::method_calls::definition_name;
use ash_asc_semantics::semantics::validate::CheckDiagnostic;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

/// Convert an `asc-frontend` semantic check diagnostic into the typed
/// block shape its reference renderer emits.
#[must_use]
pub(crate) fn from_check_diagnostic(diag: &CheckDiagnostic) -> DiagnosticBlock {
    use ash_asc_semantics::semantics::validate::DiagKind;
    let block = match diag.kind {
        DiagKind::FileError => DiagnosticBlock::file_error(&diag.path, &diag.body),
        DiagKind::Error => {
            DiagnosticBlock::asc_block(&diag.path, diag.line, diag.col, &diag.body, &diag.excerpt)
        }
        DiagKind::LintWarning => {
            DiagnosticBlock::warn_col(&diag.path, diag.line, diag.col, &diag.body, &diag.excerpt)
        }
        DiagKind::ColonWarning => DiagnosticBlock::warn_col_colon(
            &diag.path,
            diag.line,
            diag.col,
            &diag.body,
            &diag.excerpt,
        ),
    };
    block.with_code(ReportedCode::Validation)
}

/// Render `asc-frontend` strict diagnostics from a `"; "`-joined driver
/// message (`Analyze1 failed for {src}: {src}: {diag}; …`, where each
/// `{diag}` carries a ` [at L:C]` trailer) as the reference's multi-line
/// blocks: `file(line): col: N Error: {msg}` plus source excerpt + caret,
/// blank-line separated. Positioned chunks render with the chunk's own
/// file (absolute path, so the harness masks it to `<WORKDIR>`); excerpts
/// for non-target files come from `file_text` (drive-supplied disk reads).
///
/// `unresolved import` chunks keep the reference `Definition … could not
/// be found.` shape (positioned ones as blocks); chunks without a
/// position keep the old one-line shape. Returns the exact stderr body
/// (trailing newline included) plus the count, or `None` when the message
/// holds neither shape.
/// A positioned `unresolved import` chunk (file kept: the block excerpt
/// comes from the importing file, like every other block).
struct PositionedImport<'a> {
    path: String,
    file: &'a str,
    line: Option<u32>,
    column: Option<u32>,
}

/// One `"; "`-separated driver chunk, classified.
enum Chunk {
    /// A positioned diagnostic: multi-line reference block.
    Block {
        head: String,
        line: u32,
        column: u32,
    },
    /// An `unresolved import` (positioned or not).
    Import {
        path: String,
        line: Option<u32>,
        column: Option<u32>,
    },
    /// No reference shape (the caller falls back to single-line).
    Drop,
}

/// Drop a leading `{stage} failed for ` head (`Analyze1 failed for …`).
/// Only the first chunk carries it; the stage token holds no spaces or
/// colons, so a message-embedded ` failed for ` cannot false-positive.
fn strip_stage_head(piece: &str) -> &str {
    match piece.split_once(" failed for ") {
        Some((stage, rest))
            if !stage.is_empty() && !stage.contains([' ', ':']) && !rest.is_empty() =>
        {
            rest
        }
        _ => piece,
    }
}

/// Classify one `{diag}` chunk: method errors and generic positioned
/// diagnostics become blocks; `unresolved import` chunks (bare or with a
/// separator-dot trailer) become imports; anything else drops.
fn classify_chunk(diag: &str) -> Chunk {
    if diag.starts_with("Call to a possibly undefined method ") {
        if let Some((head, line, column)) = ash_as3::method_calls::parse_trailer(diag) {
            return Chunk::Block { head, line, column };
        }
        return Chunk::Drop;
    }
    // One diagnostic per chunk: an optional ` [at L:C]` trailer plus
    // the backticked path (the trailer only exists for dotted paths —
    // the parser records the separator-dot span).
    if let Some((head, line, column)) = ash_as3::method_calls::parse_trailer(diag) {
        if let Some(path) = import_path(&head) {
            return Chunk::Import {
                path,
                line: Some(line),
                column: Some(column),
            };
        }
        return Chunk::Block { head, line, column };
    }
    let rest = diag;
    if let Some(start) = rest.find("unresolved import `") {
        let after = &rest[start + "unresolved import `".len()..];
        if let Some(end) = after.find('`') {
            return Chunk::Import {
                path: after[..end].to_string(),
                line: None,
                column: None,
            };
        }
    }
    Chunk::Drop
}
/// Per-file source order: group by file in first-appearance order,
/// stable-sort each group by (line, column).
fn order_blocks(blocks: &[(String, u32, u32, String)]) -> Vec<String> {
    let mut file_order: Vec<&str> = Vec::new();
    for (file, _, _, _) in blocks {
        if !file_order.contains(&file.as_str()) {
            file_order.push(file.as_str());
        }
    }
    let mut out: Vec<String> = Vec::new();
    for file in &file_order {
        let mut group: Vec<&(String, u32, u32, String)> =
            blocks.iter().filter(|b| &b.0 == file).collect();
        group.sort_by_key(|b| (b.1, b.2));
        out.extend(group.into_iter().map(|b| b.3.clone()));
    }
    out
}

/// Render `SubCompilerFailed` records (ASC analyze diagnostics) with
/// the reference text shapes, deriving the text from the typed
/// records instead of the flattened message string.
#[must_use]
pub(crate) fn render_records(
    records: &[ash_resolve::ReportedRecord],
    target: &str,
    text: &str,
    file_text: &dyn Fn(&str) -> Option<String>,
) -> Option<(String, usize)> {
    let mut blocks: Vec<String> = Vec::new();
    let mut plain = String::new();
    for record in records {
        if let (Some(line), Some(column)) = (record.line, record.column) {
            let file = record.file.as_deref().unwrap_or(target);
            let excerpt = record_excerpt(file, target, text, file_text, line);
            blocks.push(ash_as3::method_calls::render_block(
                &display_path(file),
                line,
                column,
                &record.message,
                &excerpt,
            ));
        } else {
            use std::fmt::Write as _;
            let _ = writeln!(plain, "{target}: Error: {}", record.message);
        }
    }
    if blocks.is_empty() && plain.is_empty() {
        return None;
    }
    let mut out = String::new();
    if !blocks.is_empty() {
        out.push_str(&blocks.join("\n\n"));
        out.push('\n');
        if !plain.is_empty() {
            out.push('\n');
        }
    }
    out.push_str(&plain);
    let count = blocks.len() + plain.lines().count();
    Some((out, count))
}

fn record_excerpt(
    file: &str,
    target: &str,
    text: &str,
    file_text: &dyn Fn(&str) -> Option<String>,
    line: u32,
) -> String {
    if file == target || file == display_path(target) {
        return text
            .lines()
            .nth(line.saturating_sub(1) as usize)
            .unwrap_or("")
            .to_string();
    }
    file_text(file)
        .as_deref()
        .and_then(|body| body.lines().nth(line.saturating_sub(1) as usize))
        .unwrap_or("")
        .to_string()
}

pub(crate) fn render_asc_diagnostics(
    target: &str,
    message: &str,
    text: &str,
    file_text: &dyn Fn(&str) -> Option<String>,
) -> Option<(String, usize)> {
    // Positioned diagnostics with their source position: the driver joins
    // strict-method errors before type-table errors, but the reference
    // logs both in ASC traversal (source) order within a file, so they
    // re-sort by position per file below.
    let mut blocks: Vec<(String, u32, u32, String)> = Vec::new();
    let mut imports: Vec<PositionedImport> = Vec::new();
    for (index, piece) in message.split("; ").enumerate() {
        // The first chunk carries the `{stage} failed for {src}: ` head;
        // every chunk then reads `{file}: {diag}` (the adapter prefixes
        // each error with its own path, so one `{file}: ` layer is stripped
        // from the remainder as well). The diag itself may hold `": "`;
        // the file never does.
        let mut piece = piece;
        if index == 0 {
            piece = strip_stage_head(piece);
        }
        let (file, mut diag) = piece.split_once(": ").unwrap_or((target, piece));
        let file = if file.is_empty() { target } else { file };
        if let Some(rest) = diag.strip_prefix(&format!("{file}: ")) {
            diag = rest;
        }
        match classify_chunk(diag) {
            Chunk::Block { head, line, column } => {
                let excerpt = excerpt_for(file, target, text, file_text, line);
                blocks.push((
                    file.to_string(),
                    line,
                    column,
                    ash_as3::method_calls::render_block(
                        &display_path(file),
                        line,
                        column,
                        &head,
                        &excerpt,
                    ),
                ));
            }
            Chunk::Import { path, line, column } => {
                imports.push(PositionedImport {
                    path,
                    file,
                    line,
                    column,
                });
            }
            Chunk::Drop => {
                // Bare `unresolved import` chunks can share one driver
                // chunk; collect every backticked path in it.
                let mut rest = diag;
                while let Some(start) = rest.find("unresolved import `") {
                    let after = &rest[start + "unresolved import `".len()..];
                    if let Some(end) = after.find('`') {
                        imports.push(PositionedImport {
                            path: after[..end].to_string(),
                            file,
                            line: None,
                            column: None,
                        });
                        rest = &after[end + 1..];
                    } else {
                        break;
                    }
                }
            }
        }
    }
    if blocks.is_empty() && imports.is_empty() {
        return None;
    }
    let mut ordered_blocks = order_blocks(&blocks);
    // Positioned imports render as blocks after the ASC errors (flex2
    // logs them in the later resolveImportStatements pass); position-free
    // ones keep the old one-per-line shape.
    let mut plain = String::new();
    for import in &imports {
        if let (Some(line), Some(column)) = (import.line, import.column) {
            let excerpt = excerpt_for(import.file, target, text, file_text, line);
            ordered_blocks.push(ash_as3::method_calls::render_block(
                &display_path(import.file),
                line,
                column,
                &format!(
                    "Definition {} could not be found.",
                    definition_name(&import.path)
                ),
                &excerpt,
            ));
        } else {
            use std::fmt::Write as _;
            let _ = writeln!(
                plain,
                "{target}: Error: Definition {} could not be found.",
                import.path
            );
        }
    }
    // Blocks are blank-line separated; plain lines follow after a blank
    // separator when both shapes are present.
    let mut out = String::new();
    if !ordered_blocks.is_empty() {
        out.push_str(&ordered_blocks.join("\n\n"));
        out.push('\n');
        if !plain.is_empty() {
            out.push('\n');
        }
    }
    out.push_str(&plain);
    // True diagnostic count (the caller applies the exit-mod-256 rule
    // and the `errorCount > 100` too-many-errors info line).
    let count = ordered_blocks.len() + plain.lines().count();
    Some((out, count))
}

/// Backticked path in an `unresolved import` chunk, if any.
fn import_path(head: &str) -> Option<String> {
    let start = head.find("unresolved import `")?;
    let after = &head[start + "unresolved import `".len()..];
    let end = after.find('`')?;
    Some(after[..end].to_string())
}

/// Excerpt line for a positioned diagnostic: the target's already-loaded
/// text when the chunk names the target itself, otherwise the
/// drive-supplied sibling source (empty when unreadable).
fn excerpt_for(
    file: &str,
    target: &str,
    text: &str,
    file_text: &dyn Fn(&str) -> Option<String>,
    line: u32,
) -> String {
    if file == target {
        return text
            .lines()
            .nth(line.saturating_sub(1) as usize)
            .unwrap_or("")
            .to_string();
    }
    file_text(file)
        .as_deref()
        .and_then(|body| body.lines().nth(line.saturating_sub(1) as usize))
        .unwrap_or("")
        .to_string()
}

/// Block header path: the reference prints the absolute source path (the
/// harness masks the workdir to `<WORKDIR>`), so relative chunk names are
/// resolved against the invocation directory and lexically cleaned
/// (`./x.as` → `{cwd}/x.as`, never touching the filesystem).
pub(crate) fn display_path(file: &str) -> String {
    let path = Path::new(file);
    if path.is_absolute() {
        return file.to_string();
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| Path::new(".").to_path_buf());
    let mut out = cwd;
    for part in path.components() {
        use std::path::Component;
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(_) | Component::RootDir | Component::Prefix(_) => {
                out.push(part);
            }
        }
    }
    out.to_string_lossy().into_owned()
}
