//! `webtier-api-probe` adaptation (target-mime arm):
//! `WebTierAPI.checkSupportedTargetMimeType`
//! (`WebTierAPI.java:310-325`) accepts exactly
//! `getTargetMimeTypes()` = `{AS, MXML, CSS}` (`:358-361` — FXG is
//! deliberately excluded, and ABC is only a FileSpec type,
//! `:330-333`); anything else logs `UnsupportedFileType` and throws.
//! The probe's `bad.txt` arm throws that exception; a `.as` target
//! passes the gate. Extension matching is case-insensitive
//! (`MimeMappings.findMimeType` uses `regionMatches(true, …)`,
//! `MimeMappings.java:205-213`).
//!
//! Driven through the public CLI entry point: an accepted target
//! proceeds to the read stage (missing file → `cannot read`), a
//! rejected one stops at `Error: Unsupported file type` (exit 1).
//! The `.fxg` arm is already covered in `cli_basic.rs`.

use super::cli_basic::run_to_string;

#[test]
fn abc_and_unknown_targets_are_rejected() {
    // ABC is compilable as a *dependency* (FileSpec set) but is not a
    // supported *target* mime type.
    for target in ["Main.abc", "Main.ABC", "bad.txt"] {
        let (code, _, err) = run_to_string(&[target]);
        assert_eq!(code, 1, "{target}: stderr was: {err}");
        assert!(
            err.contains("Unsupported file type"),
            "{target}: stderr was: {err}"
        );
    }
}

#[test]
fn uppercase_and_css_targets_pass_the_mime_gate() {
    // Case-insensitive extension match: `.AS`/`.CSS` pass the gate
    // and fail later on the missing file instead.
    for target in ["Main.AS", "Main.CSS"] {
        let (code, _, err) = run_to_string(&[target]);
        assert_eq!(code, 1, "{target}: stderr was: {err}");
        assert!(
            err.contains("cannot read"),
            "{target} must pass the target-mime gate: stderr was: {err}"
        );
        assert!(
            !err.contains("Unsupported file type"),
            "{target}: stderr was: {err}"
        );
    }
}
