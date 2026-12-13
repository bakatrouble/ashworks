//! Post-driver diagnostic block formatting (compat30 blank-line pin).
//!
//! The reference `DependencyWalker` emits each `Error:` line as its own
//! block, i.e. followed by a blank line. The diagnostic bodies and the
//! error count (which is the exit code) are unchanged — only the block
//! separator is exercised here.

use mxmlc_cli::cli::drive_post::render_post_diagnostic_blocks;

#[test]
fn post_diagnostics_are_separate_blank_line_blocks() {
    let errors = vec![
        "App.mxml: Error: first diagnostic".to_string(),
        "App.mxml: Error: second diagnostic".to_string(),
    ];
    assert_eq!(
        render_post_diagnostic_blocks(&errors),
        "App.mxml: Error: first diagnostic\n\nApp.mxml: Error: second diagnostic\n\n"
    );
}

#[test]
fn post_diagnostics_keep_bodies_and_count() {
    let errors = vec![
        "App.mxml: Error: alpha".to_string(),
        "App.mxml: Error: beta".to_string(),
        "App.mxml: Error: gamma".to_string(),
    ];
    let rendered = render_post_diagnostic_blocks(&errors);
    for error in &errors {
        assert!(rendered.contains(error.as_str()), "missing body: {error}");
    }
    assert_eq!(rendered.matches(": Error:").count(), errors.len());
    assert!(rendered.ends_with("\n\n"));
}
