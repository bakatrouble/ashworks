//! Linter engine behaviour: per rule one positive case (exact
//! rule, line, column, message) and clean cases chosen to pin
//! the Royale semantics documented in
//! `docs/workflow/formatter-linter.md` — including the shapes
//! Royale does *not* flag (parenthesized operands, numeric
//! object keys, semicolons after `)`/`else`).

use flex_sdk_cli::asformat::{Diagnostic, LintOptions, RuleId, lint_source};
use std::path::{Path, PathBuf};

fn lint_only(src: &str, rule: RuleId) -> Vec<Diagnostic> {
    lint_source(src, &LintOptions::only(&[rule])).unwrap()
}

fn lint_all(src: &str) -> Vec<Diagnostic> {
    lint_source(src, &LintOptions::default()).unwrap()
}

fn the_only(src: &str, rule: RuleId) -> Diagnostic {
    let diags = lint_only(src, rule);
    assert_eq!(diags.len(), 1, "{src:?} ({rule:?}): {diags:?}");
    diags.into_iter().next().unwrap()
}

fn assert_none(src: &str, rule: RuleId) {
    let diags = lint_only(src, rule);
    assert!(diags.is_empty(), "{src:?} ({rule:?}): {diags:?}");
}

fn at(diag: &Diagnostic, line: u32, column: u32) {
    assert_eq!(
        (diag.line, diag.column),
        (line, column),
        "wrong position for {}: {diag:?}",
        diag.rule_name()
    );
}

#[test]
fn empty_statement_flags_royale_token_shapes_only() {
    // Previous significant token is `;`: only the second `;`.
    let diag = the_only("x = 1;;\n", RuleId::EmptyStatement);
    at(&diag, 1, 7);
    assert_eq!(diag.message, "Statement must not be empty");
    // Previous token is `{`, and start of file.
    at(&the_only("{\n;\n}\n", RuleId::EmptyStatement), 2, 1);
    at(&the_only(";var a = 1;\n", RuleId::EmptyStatement), 1, 1);
    // Clean: ordinary terminators, for-header separators (not
    // statements), and the shapes Royale's previous-token test
    // does not flag (`if (x);`, `else;`, `do;while (x);`).
    for src in [
        "x = 1;\n",
        "for (;;) {}\n",
        "for (var i:int = 0; i < 3; i++) {}\n",
        "if (x);\n",
        "if (x) {} else;\n",
        "do;while (x);\n",
        "while (x);\n",
    ] {
        assert_none(src, RuleId::EmptyStatement);
    }
}

#[test]
fn no_duplicate_keys_flags_ident_and_string_repeats() {
    let diag = the_only("var o = {a:1,\"a\":2};\n", RuleId::NoDuplicateKeys);
    at(&diag, 1, 14);
    assert_eq!(diag.message, "Object literal contains duplicate key 'a'");
    // Every repeat occurrence is flagged, at its own key token.
    let diags = lint_only("var o = {a:1,a:2,a:3};\n", RuleId::NoDuplicateKeys);
    let cols: Vec<u32> = diags.iter().map(|d| d.column).collect();
    assert_eq!(cols, vec![14, 18]);
    // Clean: distinct keys, numeric keys (Royale skips them),
    // and the same name in a nested object.
    for src in [
        "var o = {a:1,b:2};\n",
        "var o = {1:1,1:2};\n",
        "var o = {a:{a:1}};\n",
        "var o = {};\n",
    ] {
        assert_none(src, RuleId::NoDuplicateKeys);
    }
}

#[test]
fn no_if_boolean_flags_direct_boolean_conditions() {
    let diag = the_only("if (true) {}\n", RuleId::NoIfBoolean);
    at(&diag, 1, 5);
    assert_eq!(diag.message, "Condition is always 'true'");
    let diag = the_only("if (false) {}\n", RuleId::NoIfBoolean);
    at(&diag, 1, 5);
    assert_eq!(diag.message, "Condition is always 'false'");
    // Clean: parenthesized literal (a distinct Paren node, as in
    // Royale), other conditions, and `while` (not `if`).
    for src in ["if ((true)) {}\n", "if (x) {}\n", "while (true) {}\n"] {
        assert_none(src, RuleId::NoIfBoolean);
    }
}

#[test]
fn no_leading_zero_flags_raw_digit_after_zero() {
    let diag = the_only("var a = 0123;\n", RuleId::NoLeadingZero);
    at(&diag, 1, 9);
    assert_eq!(
        diag.message,
        "Must remove leading zeros from numeric literal '0123'"
    );
    at(&the_only("var a = 00.5;\n", RuleId::NoLeadingZero), 1, 9);
    // Clean: zero itself, fractions/exponents starting at zero,
    // hex, and ordinary numbers.
    assert_none(
        "var a = 0; var b = 0.5; var c = 0x1F; var d = 0e1; var e = 10;\n",
        RuleId::NoLeadingZero,
    );
}

#[test]
fn no_sparse_array_flags_holes_once_per_literal() {
    let diag = the_only("var a = [1,,2];\n", RuleId::NoSparseArray);
    at(&diag, 1, 9);
    assert_eq!(diag.message, "Array literals must not be sparse");
    at(&the_only("var a = [,];\n", RuleId::NoSparseArray), 1, 9);
    // Nested: one finding at the inner `[`.
    let diag = the_only("var a = [[1,,2]];\n", RuleId::NoSparseArray);
    at(&diag, 1, 10);
    // Clean: dense arrays, a trailing comma, indexing brackets,
    // and commas inside a parenthesized element.
    for src in [
        "var a = [1,2];\n",
        "var a = [1,];\n",
        "var a = b[0];\n",
        "var a = [(1,2),3];\n",
        "var a = [];\n",
    ] {
        assert_none(src, RuleId::NoSparseArray);
    }
    // A real `null` element is not a hole, but a hole next to
    // nulls still is.
    assert_eq!(
        lint_only("var a = [null,null];\n", RuleId::NoSparseArray).len(),
        0
    );
    assert_eq!(
        lint_only("var a = [null,,null];\n", RuleId::NoSparseArray).len(),
        1
    );
}

#[test]
fn no_with_flags_every_with_keyword() {
    let diag = the_only("with (o) {}\n", RuleId::NoWith);
    at(&diag, 1, 1);
    assert_eq!(diag.message, "Must not use 'with' statement");
    assert_none("var a = 1;\n", RuleId::NoWith);
}

#[test]
fn unsafe_negation_flags_negated_left_operands() {
    for src in [
        "var a = !x in y;\n",
        "var a = !x is int;\n",
        "var a = !x instanceof Object;\n",
    ] {
        let diag = the_only(src, RuleId::UnsafeNegation);
        at(&diag, 1, 9);
    }
    // Clean: parenthesized forms (the operand is a Paren node)
    // and unrelated operators.
    for src in [
        "var a = !(x in y);\n",
        "var a = (!x) in y;\n",
        "var a = x in y;\n",
        "var a = !x == y;\n",
    ] {
        assert_none(src, RuleId::UnsafeNegation);
    }
}

#[test]
fn valid_typeof_flags_invalid_compared_strings() {
    let diag = the_only("var a = typeof x == \"int\";\n", RuleId::ValidTypeof);
    at(&diag, 1, 21);
    assert_eq!(
        diag.message,
        "String 'int' is not a valid result for typeof operator"
    );
    // Either side of any equality operator counts.
    let diag = the_only("var a = \"int\" != typeof x;\n", RuleId::ValidTypeof);
    at(&diag, 1, 9);
    // Clean: every valid Royale result, a non-literal compared
    // value, a parenthesized `typeof`, and non-equality use.
    for value in [
        "boolean",
        "function",
        "number",
        "object",
        "string",
        "xml",
        "undefined",
    ] {
        assert_none(
            &format!("var a = typeof x === \"{value}\";\n"),
            RuleId::ValidTypeof,
        );
    }
    for src in [
        "var a = typeof x == y;\n",
        "var a = (typeof x) == \"int\";\n",
        "var a = typeof x + \"int\";\n",
    ] {
        assert_none(src, RuleId::ValidTypeof);
    }
}

#[test]
fn parse_failures_are_errors_not_diagnostics() {
    for src in ["package {\n", "var s = \"abc;\n", "var a = ;\n"] {
        let err = lint_source(src, &LintOptions::default()).unwrap_err();
        assert!(err.line >= 1, "{src:?}: {err:?}");
        assert!(!err.message.is_empty(), "{src:?}: {err:?}");
        let diag = err.diagnostic();
        assert_eq!(diag.rule, None);
        assert_eq!(diag.rule_name(), "parse-error");
        assert_eq!(
            diag.render("A.as"),
            format!(
                "A.as:{}:{}: parse-error: {}",
                err.line, err.column, err.message
            )
        );
    }
}

#[test]
fn rule_selection_and_defaults() {
    // Defaults are exactly the eight Royale default-on rules;
    // the twelve non-default syntactic rules are opt-in.
    let defaults = [
        RuleId::EmptyStatement,
        RuleId::NoDuplicateKeys,
        RuleId::NoIfBoolean,
        RuleId::NoLeadingZero,
        RuleId::NoSparseArray,
        RuleId::NoWith,
        RuleId::UnsafeNegation,
        RuleId::ValidTypeof,
    ];
    for rule in RuleId::ALL {
        assert_eq!(
            LintOptions::default().is_enabled(rule),
            defaults.contains(&rule),
            "{rule:?}"
        );
        assert_eq!(RuleId::from_name(rule.name()), Some(rule));
    }
    assert_eq!(RuleId::from_name("no-such-rule"), None);
    let src = "with (o) {}\nvar a = 0123;\n";
    assert_eq!(lint_all(src).len(), 2);
    let opts = LintOptions::default().without(RuleId::NoWith);
    let diags = lint_source(src, &opts).unwrap();
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, Some(RuleId::NoLeadingZero));
    assert!(
        lint_source(src, &LintOptions::only(&[]))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn findings_are_sorted_by_position_and_render_stably() {
    // Token rules run before AST rules here, so generation order
    // is the reverse of position order; output must be sorted.
    let diags = lint_all("if (true) {}\nvar a = 0123;\n");
    let keys: Vec<(Option<RuleId>, u32, u32)> =
        diags.iter().map(|d| (d.rule, d.line, d.column)).collect();
    assert_eq!(
        keys,
        vec![
            (Some(RuleId::NoIfBoolean), 1, 5),
            (Some(RuleId::NoLeadingZero), 2, 9),
        ]
    );
    let diag = the_only("x = 1;;\n", RuleId::EmptyStatement);
    assert_eq!(
        diag.render("A.as"),
        "A.as:1:7: empty-statement: Statement must not be empty"
    );
}

fn walk_as(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk_as(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "as") {
            out.push(path);
        }
    }
}

/// Lossy read: SDK sources may carry non-UTF-8 comment bytes,
/// which must not panic a smoke run.
fn read_lossy(path: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned()
}

#[test]
fn fabricated_corpus_lints_without_panic() {
    let root = golden_harness::corpus::manifest_dir().join("../../tests/fabricated/as3");
    let mut files = Vec::new();
    walk_as(&root, &mut files);
    assert!(files.len() >= 100, "corpus shrank: {} files", files.len());
    let mut parsed = 0usize;
    let mut refused = 0usize;
    let mut findings = 0usize;
    for path in &files {
        let src = read_lossy(path);
        match lint_source(&src, &LintOptions::default()) {
            Ok(diags) => {
                parsed += 1;
                findings += diags.len();
                assert!(
                    diags.iter().all(|d| d.rule.is_some()),
                    "{}: parse diagnostic leaked into findings",
                    path.display()
                );
            }
            Err(_) => refused += 1,
        }
    }
    eprintln!(
        "fabricated corpus lint: {parsed} parsed, {refused} parse-error, {findings} findings"
    );
    // Same parse gate as the formatter's round-trip proof
    // (114 parsed / 8 refused at slice-1 time).
    assert!(parsed >= 100, "only {parsed} corpus files parse");
    assert!(refused >= 1, "corpus should include refusal cases");
}

#[test]
fn sdk_framework_smoke_no_panic_deterministic() {
    let root = golden_harness::corpus::manifest_dir()
        .join("../../apache-flex-sdk-4.16.1-src/frameworks/projects/framework/src");
    let mut files = Vec::new();
    walk_as(&root, &mut files);
    if files.is_empty() {
        // The SDK source is git-ignored; absent checkouts skip.
        eprintln!("sdk smoke skipped: no framework sources");
        return;
    }
    let mut parsed = 0usize;
    let mut refused = 0usize;
    let mut findings = 0usize;
    for path in files.iter().take(60) {
        let src = read_lossy(path);
        match lint_source(&src, &LintOptions::default()) {
            Ok(diags) => {
                parsed += 1;
                findings += diags.len();
                // Deterministic: a second run is identical.
                assert_eq!(lint_source(&src, &LintOptions::default()).unwrap(), diags);
            }
            Err(_) => refused += 1,
        }
    }
    eprintln!(
        "sdk smoke ({} files): {parsed} parsed, {refused} parse-error, {findings} findings",
        parsed + refused
    );
    assert!(parsed >= 10, "only {parsed} SDK files parse");
}
