//! Slice-3 suppression directives: Royale's `// @linter:off` /
//! `// @linter:on` (exact trimmed-tag equality in `ASLinter.java`).
//! Token rules toggle at the token; AST rules use the nearest
//! tag before the *node*, so a directive embedded inside a node
//! does not suppress that node's finding.

use super::fmt_lint_support::run_lint_with_stdin as run_with_stdin;
use flex_lint::{Diagnostic, LintOptions, RuleId, lint_source};
use std::io::Cursor;
use std::process::ExitCode;

fn lint_all(src: &str) -> Vec<Diagnostic> {
    lint_source(src, &LintOptions::default()).unwrap()
}

fn lint_only(src: &str, rule: RuleId) -> Vec<Diagnostic> {
    lint_source(src, &LintOptions::only(&[rule])).unwrap()
}

fn assert_none(src: &str, rule: RuleId) {
    let diags = lint_only(src, rule);
    assert!(diags.is_empty(), "{src:?} ({rule:?}): {diags:?}");
}

#[test]
fn linter_off_suppresses_token_and_ast_rules_until_on() {
    // Token rule (`no-leading-zero`) and AST rule (`no-if-boolean`)
    // are both off between the tags; the later finding is back on.
    let src = "// @linter:off\nvar a = 0123;\nif (true) {}\n// @linter:on\nvar b = 0456;\n";
    let diags = lint_all(src);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].rule, Some(RuleId::NoLeadingZero));
    assert_eq!((diags[0].line, diags[0].column), (5, 9));
    // Without the directives the same shapes produce both findings.
    assert_eq!(lint_all("var a = 0123;\nif (true) {}\n").len(), 2);
}

#[test]
fn linter_off_without_on_suppresses_to_end_of_file() {
    assert_none(
        "// @linter:off\nvar a = 0123;\nif (true) {}\nwith (o) {}\n",
        RuleId::NoLeadingZero,
    );
    let src = "// @linter:off\nvar a = 0123;\nif (true) {}\nwith (o) {}\n";
    assert!(lint_all(src).is_empty(), "{:?}", lint_all(src));
    // An unmatched `@linter:on` is a no-op (already on).
    let diags = lint_all("// @linter:on\nvar a = 0123;\n");
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].rule, Some(RuleId::NoLeadingZero));
}

#[test]
fn off_on_repeated_toggles_last_tag_before_the_finding_wins() {
    let src = "// @linter:off\nvar a = 01;\n// @linter:on\nvar b = 02;\n// @linter:off\nvar c = 03;\n// @linter:on\nvar d = 04;\n";
    let cols: Vec<u32> = lint_all(src).iter().map(|d| d.line).collect();
    assert_eq!(cols, vec![4, 8]);
}

#[test]
fn directive_spellings_match_royale_trimmed_equality() {
    // Counted: no space after `//`, trailing spaces, block
    // comments, and a tag alone on a line inside a block comment.
    for src in [
        "//@linter:off\nvar a = 0123;\n",
        "// @linter:off   \nvar a = 0123;\n",
        "/* @linter:off */\nvar a = 0123;\n",
        "/*\n@linter:off\n*/\nvar a = 0123;\n",
        "/*@linter:off*/ var a = 0123;\n",
    ] {
        assert_none(src, RuleId::NoLeadingZero);
    }
    // Not counted (Royale's `equals` on the trimmed text): the
    // colon-less spelling the release notes paraphrase, extra
    // words, different case, and an ASDoc opener whose inner
    // text starts with `*`.
    for src in [
        "// @linteroff\nvar a = 0123;\n",
        "// @linter:off no-leading-zero\nvar a = 0123;\n",
        "// @LINTER:OFF\nvar a = 0123;\n",
        "/** @linter:off */\nvar a = 0123;\n",
        // Java `trim()` does not strip U+00A0.
        "//\u{A0}@linter:off\nvar a = 0123;\n",
    ] {
        let diags = lint_only(src, RuleId::NoLeadingZero);
        assert_eq!(diags.len(), 1, "{src:?}: {diags:?}");
    }
}

#[test]
fn directive_inside_a_string_literal_is_not_a_directive() {
    // The comment-like text is token text, not trivia-gap text.
    let src = "var s = \"// @linter:off\";\nvar a = 0123;\n";
    assert_eq!(lint_only(src, RuleId::NoLeadingZero).len(), 1);
    let src = "var s = \"/* @linter:off */\";\nvar a = 0123;\n";
    assert_eq!(lint_only(src, RuleId::NoLeadingZero).len(), 1);
}

#[test]
fn token_rules_use_the_token_position() {
    // A trailing directive does not retroactively suppress the
    // finding earlier on the same line.
    let src = "var a = 0123; // @linter:off\nvar b = 0456;\n";
    let diags = lint_only(src, RuleId::NoLeadingZero);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!((diags[0].line, diags[0].column), (1, 9));
}

#[test]
fn node_rules_use_the_node_start_not_the_diagnostic_position() {
    // `valid-typeof`: the off comment sits between the equality
    // node start (`typeof`) and the string the diagnostic points
    // at — Royale's node visitor still reports it.
    let src = "var a = typeof x == /* @linter:off */ \"int\";\n";
    assert_eq!(lint_only(src, RuleId::ValidTypeof).len(), 1);
    // The same off before the whole expression does suppress it.
    assert_none(
        "// @linter:off\nvar a = typeof x == \"int\";\n",
        RuleId::ValidTypeof,
    );
    // `no-if-boolean`: an off inside the condition parentheses is
    // after the `if` node start, so the finding stands.
    let src = "if (/* @linter:off */ true) {}\n";
    assert_eq!(lint_only(src, RuleId::NoIfBoolean).len(), 1);
    // `no-duplicate-keys`: an on inside the object literal is
    // after the literal node start, so the repeat key stays
    // suppressed; code after the literal is on again.
    let src = "// @linter:off\nvar o = {a:1, // @linter:on\na:2};\nvar b = 0123;\n";
    assert_none(src, RuleId::NoDuplicateKeys);
    let diags = lint_all(src);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].rule, Some(RuleId::NoLeadingZero));
    assert_eq!(diags[0].line, 4);
}

#[test]
fn suppression_covers_all_rules_not_one_named_rule() {
    let src = "// @linter:off\nwith (o) {}\nvar a = [1,,2];\nvar b = typeof x == \"int\";\nvar c = !x in y;\n// @linter:on\n";
    assert!(lint_all(src).is_empty(), "{:?}", lint_all(src));
    let bare = "with (o) {}\nvar a = [1,,2];\nvar b = typeof x == \"int\";\nvar c = !x in y;\n";
    let rules: Vec<Option<RuleId>> = lint_all(bare).iter().map(|d| d.rule).collect();
    assert_eq!(
        rules,
        vec![
            Some(RuleId::NoWith),
            Some(RuleId::NoSparseArray),
            Some(RuleId::ValidTypeof),
            Some(RuleId::UnsafeNegation),
        ]
    );
}

#[test]
fn directives_do_not_suppress_parse_failures() {
    let err = lint_source("// @linter:off\npackage {\n", &LintOptions::default()).unwrap_err();
    assert_eq!(err.diagnostic().rule_name(), "parse-error");
}

fn run_stdin(args: &[&str], stdin: &str) -> (ExitCode, String) {
    let mut input = Cursor::new(stdin.as_bytes().to_vec());
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let cli_args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let code = run_with_stdin(&cli_args, &mut input, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap())
}

#[test]
fn cli_exit_codes_follow_suppression() {
    // Fully suppressed: clean exit, no output.
    let (code, out) = run_stdin(&["-"], "// @linter:off\nvar a = 0123;\n");
    assert_eq!(code, ExitCode::from(0), "{out}");
    assert_eq!(out, "");
    // Partially suppressed: exit 1 with only the unsuppressed line.
    let (code, out) = run_stdin(&["-"], "var a = 0123;\n// @linter:off\nvar b = 0456;\n");
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert_eq!(
        out,
        "<stdin>:1:9: no-leading-zero: Must remove leading zeros from numeric literal '0123'\n"
    );
}
