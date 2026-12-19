//! Reference-shaped diagnostic rendering for sub-compiler adapters.
//!
//! Java map: the `ConsoleLogger` line formats
//! (`modules/compiler/src/java/flex2/compiler/util/ConsoleLogger.java` +
//! `AbstractLogger.formatPrefix`). Every block ends with a newline; blocks
//! join with a blank line. The harness canonicalizes trailing whitespace,
//! so this matches the reference byte-for-byte after normalization.

/// Read the excerpt line the way `FileUtil.readLine` does: 1-based, the
/// first line when `line` < 1 (Java loops zero times), empty past EOF.
fn excerpt_line<'a>(lines: &[&'a str], line: i32) -> &'a str {
    if line < 1 {
        return lines.first().copied().unwrap_or("");
    }
    usize::try_from(line)
        .ok()
        .and_then(|n| n.checked_sub(1))
        .and_then(|index| lines.get(index))
        .copied()
        .unwrap_or("")
}

/// `Logger.logError(path, line, msg)`: `{path}({line}):  Error: {msg}` plus
/// the source line (SAC parse errors, e.g. CSS `{ expected.`).
#[must_use]
pub fn error_line(path: &str, line: i32, message: &str, lines: &[&str]) -> String {
    format!(
        "{path}({line}):  Error: {message}\n\n{}\n",
        excerpt_line(lines, line)
    )
}

/// Render `(line, message)` warnings as generic warning blocks.
#[must_use]
pub fn warning_blocks(path: &str, lines: &[&str], warnings: &[(u32, String)]) -> Vec<String> {
    warnings
        .iter()
        .map(|(line, message)| {
            generic(
                path,
                i32::try_from(*line).unwrap_or(i32::MAX),
                true,
                message,
                lines,
            )
        })
        .collect()
}

/// Generic `log(message)` with a line and no column:
/// `{path}({line}): Error: {msg}` / `{path}({line}): Warning: {msg}` plus
/// the source line (StyleModule / descriptor errors).
#[must_use]
pub fn generic(path: &str, line: i32, warning: bool, message: &str, lines: &[&str]) -> String {
    let level = if warning { "Warning" } else { "Error" };
    format!(
        "{path}({line}): {level}: {message}\n\n{}\n",
        excerpt_line(lines, line)
    )
}

/// `Logger.logError(path, msg)` with no path: `Error: {msg}` (the
/// `@charset` encoding error, which carries the file path inside).
#[must_use]
pub fn pathless_error(message: &str) -> String {
    format!("Error: {message}\n")
}

/// `{path}: Error: {msg}` with no line (MXML `@Embed` transcoding errors,
/// which the reference reports file-wide without positions).
#[must_use]
pub fn file_error(path: &str, message: &str) -> String {
    format!("{path}: Error: {message}\n")
}

/// `{path}: Error: Error parsing stylesheet: {path}` (CSS files) or the
/// `{path}({line}): Error: …` shape with the style-tag excerpt (MXML).
#[must_use]
pub fn stylesheet_parse_error(path: &str, style_line: Option<(i32, &str)>) -> String {
    match style_line {
        Some((line, excerpt)) => {
            format!("{path}({line}): Error: Error parsing stylesheet: {path}\n\n{excerpt}\n")
        }
        None => format!("{path}: Error: Error parsing stylesheet: {path}\n"),
    }
}

/// One `[Embed]` transcoding block. With a column:
/// `{path}({line}): col: {col}: Error: {msg}` + excerpt + caret; without:
/// `{path}({line}): Error: {msg}` + excerpt. An empty excerpt (the trailing
/// `Unable to transcode` block) still carries the caret line.
#[must_use]
pub fn embed_block(
    path: &str,
    line: u32,
    col: Option<u32>,
    message: &str,
    excerpt: &str,
) -> String {
    match col {
        Some(col) => {
            let caret = caret_for(excerpt, col);
            format!("{path}({line}): col: {col}: Error: {message}\n\n{excerpt}\n{caret}\n")
        }
        None => format!("{path}({line}): Error: {message}\n\n{excerpt}\n"),
    }
}

/// `getLinePointer`: `^` at column 1 (or non-positive), else spaces with
/// tabs preserved.
fn caret_for(excerpt: &str, col: u32) -> String {
    if col <= 1 {
        return "^".to_string();
    }
    let mut caret = String::new();
    for (index, ch) in excerpt.chars().enumerate() {
        if index + 1 >= col as usize {
            break;
        }
        caret.push(if ch == '\t' { '\t' } else { ' ' });
    }
    caret.push('^');
    caret
}

/// One ASC syntax/lexical error block. Unlike [`embed_block`], the ASC
/// `ConsoleLogger` shape carries no second colon after the column:
/// `{path}({line}): col: {col} Error: {msg}` + excerpt + caret.
#[must_use]
pub fn asc_block(path: &str, line: u32, col: u32, message: &str, excerpt: &str) -> String {
    let caret = caret_for(excerpt, col);
    format!("{path}({line}): col: {col} Error: {message}\n\n{excerpt}\n{caret}\n")
}

/// One FXG version-drift warning block: the `ConsoleLogger` warning shape
/// carries the column but no second colon:
/// `{path}({line}): col: {col} Warning: {msg}` + excerpt + caret.
#[must_use]
pub fn warn_col(path: &str, line: u32, col: u32, message: &str, excerpt: &str) -> String {
    let caret = caret_for(excerpt, col);
    format!("{path}({line}): col: {col} Warning: {message}\n\n{excerpt}\n{caret}\n")
}

/// `{path}({line}): col: {col}: Warning: {msg}` + excerpt + caret
/// (flex2 `localizedWarning2` shape for extension warnings).
#[must_use]
pub fn warn_col_colon(path: &str, line: u32, col: u32, message: &str, excerpt: &str) -> String {
    let caret = caret_for(excerpt, col);
    format!("{path}({line}): col: {col}: Warning: {message}\n\n{excerpt}\n{caret}\n")
}

/// Join blocks the way consecutive `printError` calls land on stderr.
#[must_use]
pub fn join_blocks(blocks: &[String]) -> String {
    let mut body = blocks.join("\n");
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    body
}
