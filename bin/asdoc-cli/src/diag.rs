//! `ConsoleLogger`-shaped diagnostic blocks
//! (`ConsoleLogger.java:179-186,284-294`, pointer `:378-401`):
//! `{path}({line}): col: {col} Error: {msg}` + blank + excerpt +
//! caret line; file-level errors are `{path}: Error: {msg}`.
//! Callers append the trailing blank line the reference prints
//! after every error (`printError`, `:362-370`).

/// Reference block for a positioned error (`ConsoleLogger.java:284-294`).
#[must_use]
pub fn error_block(path: &str, src: &str, offset: usize, body: &str) -> String {
    let offset = offset.min(src.len());
    let (line, col, excerpt) = locate(src, offset);
    error_block_line(path, &excerpt, col, body, line, "Error")
}

/// Lint warning block: same `ConsoleLogger` shape, `Warning:` label
/// (`LintEvaluator.simpleLogWarnings`, `LintEvaluator.java:2903-2937`).
#[must_use]
pub fn warning_block(path: &str, src: &str, offset: usize, body: &str) -> String {
    let offset = offset.min(src.len());
    let (line, col, excerpt) = locate(src, offset);
    error_block_line(path, &excerpt, col, body, line, "Warning")
}

/// Same block from an already-known 1-based line/column (parse errors).
#[must_use]
pub fn error_block_at(path: &str, src: &str, line: u32, col: u32, body: &str) -> String {
    let excerpt = src
        .lines()
        .nth(usize::try_from(line.saturating_sub(1)).unwrap_or(0))
        .unwrap_or_default()
        .trim_end_matches('\r')
        .to_string();
    error_block_line(path, &excerpt, col, body, line, "Error")
}

fn error_block_line(
    path: &str,
    excerpt: &str,
    col: u32,
    body: &str,
    line: u32,
    label: &str,
) -> String {
    // A leading `\u{1}` selects the colon-suffixed header
    // (`col: {col}: Error:`, SyntaxTreeEvaluator positions —
    // probed for multiple-constructor definitions).
    if let Some(rest) = body.strip_prefix('\u{1}') {
        return format!(
            "{path}({line}): col: {col}: {label}: {rest}\n\n{excerpt}\n{}",
            line_pointer(excerpt, col)
        );
    }
    format!(
        "{path}({line}): col: {col} {label}: {body}\n\n{excerpt}\n{}",
        line_pointer(excerpt, col)
    )
}

/// Colon variant (`{path}({line}): col: {col}: Error: {body}`):
/// the `CompilerMessage` log shape when a column is present
/// (`AbstractLogger.formatPrefix`, `AbstractLogger.java:103-116`).
#[must_use]
pub fn error_block_colon_at(path: &str, src: &str, line: u32, col: u32, body: &str) -> String {
    let excerpt = src
        .lines()
        .nth(usize::try_from(line.saturating_sub(1)).unwrap_or(0))
        .unwrap_or_default()
        .trim_end_matches('\r')
        .to_string();
    format!(
        "{path}({line}): col: {col}: Error: {body}\n\n{excerpt}\n{}",
        line_pointer(&excerpt, col)
    )
}

/// MXML-generated-code error block (`logError(path, line, msg)`,
/// `ConsoleLogger.java:179-186`): line only, no column/caret —
/// the shape the reference uses for `<fx:Script>` diagnostics.
#[must_use]
pub fn error_block_mxml(path: &str, src: &str, offset: usize, body: &str) -> String {
    let body = body.strip_prefix('\u{1}').unwrap_or(body);
    if offset == 0 {
        // Positionless synthetic node (omitted-`trace` empty
        // statement): the reference's generated-code line map
        // renders it at line -1 with the file's first line
        // (probed).
        let excerpt = src.lines().next().unwrap_or_default();
        return format!("{path}(-1):  Error: {body}\n\n{excerpt}");
    }
    let offset = offset.min(src.len());
    let (line, _col, excerpt) = locate(src, offset);
    format!("{path}({line}):  Error: {body}\n\n{excerpt}")
}

/// Line-only lint warning block for `<fx:Script>` diagnostics.
#[must_use]
pub fn warning_block_mxml(path: &str, src: &str, offset: usize, body: &str) -> String {
    if offset == 0 {
        let excerpt = src.lines().next().unwrap_or_default();
        return format!("{path}(-1): Warning: {body}\n\n{excerpt}");
    }
    let offset = offset.min(src.len());
    let (line, _col, excerpt) = locate(src, offset);
    format!("{path}({line}): Warning: {body}\n\n{excerpt}")
}

/// File-level error block (`{path}: Error: {body}`, no position).
#[must_use]
pub fn file_error_block(path: &str, body: &str) -> String {
    format!("{path}: Error: {body}")
}

fn locate(src: &str, offset: usize) -> (u32, u32, String) {
    let before = &src[..offset];
    let line = u32::try_from(before.matches('\n').count()).unwrap_or(u32::MAX) + 1;
    let line_start = before.rfind('\n').map_or(0, |pos| pos + 1);
    let col = u32::try_from(src[line_start..offset].chars().count()).unwrap_or(u32::MAX) + 1;
    let excerpt = src[offset.saturating_sub(offset - line_start)..]
        .lines()
        .next()
        .unwrap_or_default()
        .trim_end_matches('\r')
        .to_string();
    (line, col, excerpt)
}

/// `ConsoleLogger.getLinePointer` (`:378-401`): tabs preserved.
fn line_pointer(excerpt: &str, col: u32) -> String {
    if col == 0 {
        return "^".to_string();
    }
    let mut pointer = String::new();
    for ch in excerpt.chars().take(usize::try_from(col - 1).unwrap_or(0)) {
        pointer.push(if ch == '\t' { '\t' } else { ' ' });
    }
    pointer.push('^');
    pointer
}
