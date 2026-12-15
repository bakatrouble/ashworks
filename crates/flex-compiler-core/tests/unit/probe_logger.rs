//! `logger-probe` adaptation: the `ConsoleLogger`/`AbstractLogger`
//! block shapes the probe drives through every overload, as rendered
//! by `adapters::report` (`src/adapters/report.rs`).
//!
//! Java rules (`flex2/compiler/util/ConsoleLogger.java` +
//! `AbstractLogger.java`):
//!
//! * `logError(path, line, error)` (`:179-186`): `path(line):  Error: …`
//!   (two spaces — `": " + " "`) plus blank line and the source line;
//! * `logError/logWarning(path, line, col, …, source)` (`:284-319`):
//!   `path(line): col: N Error|Warning: …` plus blank line, the source
//!   line and a caret line whose tabs mirror the source
//!   (`getLinePointer`, `:378-401`: `^` at column ≤ 1, else one
//!   space/tab per preceding column);
//! * `log(ILocalizableMessage)` prefix (`AbstractLogger.formatPrefix`):
//!   `path(line): col: N: Error: …` — a colon after the column — and
//!   `path(line): Error: …` without one; consecutive `printError`
//!   calls land as blank-line-separated blocks.
//!
//! The probe's remaining surface (per-level enabled flags,
//! error/warning counts, `needsCompilation`/`includedFile*`,
//! the `errorCode` overloads' ignored code parameter, and the
//! `ThreadLocalToolkit` logger slot) has no Rust logger type —
//! recorded in `docs/workflow/probe-adaptation.md` (util slice).

use flex_compiler_core::adapters::report::{
    asc_block, embed_block, error_line, generic, join_blocks, pathless_error,
    stylesheet_parse_error, warn_col, warn_col_colon,
};

const LINES: &[&str] = &["one", "two", "three"];

#[test]
fn log_error_path_line_block_matches_console_logger() {
    // `logError(path, line, error)`: two spaces after the colon,
    // excerpt is the 1-based source line.
    assert_eq!(
        error_line("p", 2, "error", LINES),
        "p(2):  Error: error\n\ntwo\n"
    );
    // `FileUtil.readLine` with line < 1 returns the first line.
    assert_eq!(
        error_line("p", 0, "error", LINES),
        "p(0):  Error: error\n\none\n"
    );
    // Past EOF the excerpt is empty (the block still ends with its
    // blank separator lines).
    assert_eq!(
        error_line("p", 99, "error", LINES),
        "p(99):  Error: error\n\n\n"
    );
}

#[test]
fn generic_message_prefix_matches_format_prefix() {
    // `log(ILocalizableMessage)` with path+line and no column
    // (`AbstractLogger.formatPrefix`): single space, level word.
    assert_eq!(
        generic("p", 2, false, "error", LINES),
        "p(2): Error: error\n\ntwo\n"
    );
    assert_eq!(
        generic("p", 2, true, "warn", LINES),
        "p(2): Warning: warn\n\ntwo\n"
    );
}

#[test]
fn path_line_col_blocks_match_console_logger_source_variant() {
    // `logError(path, line, col, error, source)` / the `logWarning`
    // twin: no colon after the column, a space before the level word,
    // then excerpt + caret. The caret preserves source tabs
    // (`getLinePointer(col, source)`).
    assert_eq!(
        asc_block("p", 2, 3, "error", "a\tb"),
        "p(2): col: 3 Error: error\n\na\tb\n \t^\n"
    );
    assert_eq!(
        warn_col("p", 2, 3, "warn", "src"),
        "p(2): col: 3 Warning: warn\n\nsrc\n  ^\n"
    );
    // Column 1 (and the Java `col <= 0` guard) puts the caret first.
    assert_eq!(
        asc_block("p", 2, 1, "error", "a\tb"),
        "p(2): col: 1 Error: error\n\na\tb\n^\n"
    );
    assert_eq!(
        asc_block("p", 2, 0, "error", "a\tb"),
        "p(2): col: 0 Error: error\n\na\tb\n^\n"
    );
}

#[test]
fn localized_prefix_blocks_carry_colon_after_column() {
    // The `formatPrefix` shape (path, line, column, level): colon
    // after the column value. Without a column the excerpt block
    // carries no caret line.
    assert_eq!(
        embed_block("p", 2, Some(3), "error", "src"),
        "p(2): col: 3: Error: error\n\nsrc\n  ^\n"
    );
    assert_eq!(
        warn_col_colon("p", 2, 3, "warn", "src"),
        "p(2): col: 3: Warning: warn\n\nsrc\n  ^\n"
    );
    assert_eq!(
        embed_block("p", 2, None, "error", "src"),
        "p(2): Error: error\n\nsrc\n"
    );
    // An empty excerpt at column 1 still carries the caret line.
    assert_eq!(
        embed_block("p", 2, Some(1), "error", ""),
        "p(2): col: 1: Error: error\n\n\n^\n"
    );
}

#[test]
fn pathless_and_stylesheet_blocks_match() {
    // `logError(error)` with no path; stylesheet parse errors ride
    // the same `logError(path, line, …)` shape with the stylesheet
    // path repeated as the message.
    assert_eq!(pathless_error("error"), "Error: error\n");
    assert_eq!(
        stylesheet_parse_error("p.css", Some((2, "two"))),
        "p.css(2): Error: Error parsing stylesheet: p.css\n\ntwo\n"
    );
    assert_eq!(
        stylesheet_parse_error("p.css", None),
        "p.css: Error: Error parsing stylesheet: p.css\n"
    );
}

#[test]
fn consecutive_blocks_join_with_a_blank_line() {
    // Each `printError`/`printWarning` call ends its block with a
    // newline; the next block follows after one blank line.
    assert_eq!(
        join_blocks(&["a\n".to_string(), "b\n".to_string()]),
        "a\n\nb\n"
    );
    assert_eq!(join_blocks(&["a".to_string()]), "a\n");
    assert_eq!(join_blocks(&[]), "");
}
