//! Trivia-layer rules (FLEX-21 follow-up 3): `empty-comment`,
//! `missing-asdoc`, and `no-constructor-return-type` — exact
//! positions/messages, Royale exclusions (incl. the
//! `lines[0]` empty-ASDoc quirk), default-off guards, and
//! suppression checks. Helpers mirror `lint_tests`.

use flex_sdk_cli::asformat::{Diagnostic, LintOptions, RuleId, lint_source};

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

/// Default-off guard: no finding for `rule` under defaults.
fn assert_default_off(src: &str, rule: RuleId) {
    let diags = lint_all(src);
    assert!(
        diags.iter().all(|d| d.rule != Some(rule)),
        "{src:?} fired {rule:?} by default: {diags:?}"
    );
}

#[test]
fn empty_comment_flags_whitespace_only_comments() {
    let diag = the_only("//\nvar a = 1;\n", RuleId::EmptyComment);
    at(&diag, 1, 1);
    assert_eq!(diag.message, "Comment must not be empty");
    let diag = the_only("/*   */\nvar a = 1;\n", RuleId::EmptyComment);
    at(&diag, 1, 1);
    // Trailing empty comment after code.
    let diag = the_only("var a = 1; //\n", RuleId::EmptyComment);
    at(&diag, 1, 12);
    // Non-empty line/block comments and comment-like text inside
    // string literals are clean.
    assert_none("// note\nvar a = 1;\n", RuleId::EmptyComment);
    assert_none("/* note */\nvar a = 1;\n", RuleId::EmptyComment);
    assert_none("var s = \"//\";\n", RuleId::EmptyComment);
    assert_none("var s = \"/* */\";\n", RuleId::EmptyComment);
    assert_default_off("//\nvar a = 1;\n", RuleId::EmptyComment);
    assert_none("// @linter:off\n//\nvar a = 1;\n", RuleId::EmptyComment);
}

#[test]
fn missing_asdoc_flags_public_apis_without_docs() {
    let src = "package p {\npublic class C {}\n}\n";
    let diag = the_only(src, RuleId::MissingAsDoc);
    at(&diag, 2, 8);
    assert_eq!(diag.message, "Public APIs must have ASDoc comments");
    // One-line ASDoc directly above satisfies it; metadata
    // between the comment and the declaration does not break
    // attachment.
    assert_none(
        "package p {\n/** Docs. */\npublic class C {}\n}\n",
        RuleId::MissingAsDoc,
    );
    assert_none(
        "package p {\n/** Docs. */\n[Bindable]\npublic class C {}\n}\n",
        RuleId::MissingAsDoc,
    );
    // A plain comment in between breaks attachment (Royale's
    // token-before-the-definition test).
    assert_eq!(
        lint_only(
            "package p {\n/** Docs. */\n// note\npublic class C {}\n}\n",
            RuleId::MissingAsDoc
        )
        .len(),
        1
    );
    // Non-public declarations are exempt.
    assert_none(
        "package p {\n/** Docs. */\npublic class C {\nprivate function f():void {}\n}\n}\n",
        RuleId::MissingAsDoc,
    );
    assert_none("package p {\nclass C {}\n}\n", RuleId::MissingAsDoc);
    // Methods and fields without docs flag at their spans.
    let diag = the_only(
        "package p {\n/** Docs. */\npublic class C {\npublic function f():void {}\n}\n}\n",
        RuleId::MissingAsDoc,
    );
    at(&diag, 4, 8);
    let diag = the_only(
        "package p {\n/** Docs. */\npublic class C {\npublic var x:int;\n}\n}\n",
        RuleId::MissingAsDoc,
    );
    at(&diag, 4, 8);
    assert_default_off(src, RuleId::MissingAsDoc);
    assert_none(
        "// @linter:off\npackage p {\npublic class C {}\n}\n",
        RuleId::MissingAsDoc,
    );
}

#[test]
fn missing_asdoc_empty_variant_and_first_line_quirk() {
    // Wholly-empty ASDoc: reported at the comment token.
    let diag = the_only(
        "package p {\n/** */\npublic class C {}\n}\n",
        RuleId::MissingAsDoc,
    );
    at(&diag, 2, 1);
    assert_eq!(diag.message, "ASDoc comments must not be empty");
    // Royale's isDocCommentEmpty reads lines[0] on every loop
    // iteration, so a conventional multi-line ASDoc whose
    // first body line is blank counts as empty — mirrored
    // deliberately (see lint_docs module doc).
    let diag = the_only(
        "package p {\n/**\n * Docs.\n */\npublic class C {}\n}\n",
        RuleId::MissingAsDoc,
    );
    at(&diag, 2, 1);
    assert_eq!(diag.message, "ASDoc comments must not be empty");
    // First-line content (even after the leading *) is enough.
    assert_none(
        "package p {\n/** Docs.\n * More.\n */\npublic class C {}\n}\n",
        RuleId::MissingAsDoc,
    );
}

#[test]
fn no_constructor_return_type_flags_typed_constructors() {
    let src = "package p {\npublic class C {\npublic function C():void {}\n}\n}\n";
    let diag = the_only(src, RuleId::NoConstructorReturnType);
    at(&diag, 3, 17);
    assert_eq!(
        diag.message,
        "Constructor 'C' must not specify 'void' return type"
    );
    // No return type: clean. Regular methods may declare one.
    assert_none(
        "package p {\npublic class C {\npublic function C() {}\n}\n}\n",
        RuleId::NoConstructorReturnType,
    );
    assert_none(
        "package p {\npublic class C {\npublic function f():void {}\n}\n}\n",
        RuleId::NoConstructorReturnType,
    );
    // An accessor named as the class is not a constructor.
    assert_none(
        "package p {\npublic class C {\npublic function get C():int { return 1; }\n}\n}\n",
        RuleId::NoConstructorReturnType,
    );
    // Case-sensitive name equality: `c` in class C is a method.
    assert_none(
        "package p {\npublic class C {\npublic function c():void {}\n}\n}\n",
        RuleId::NoConstructorReturnType,
    );
    assert_default_off(src, RuleId::NoConstructorReturnType);
    assert_none(
        "// @linter:off\npackage p {\npublic class C {\npublic function C():void {}\n}\n}\n",
        RuleId::NoConstructorReturnType,
    );
}
