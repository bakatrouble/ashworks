//! Regression tests for stylesheet validation (`check_stylesheet`).

use flex_css::{CheckLevel, check_stylesheet, check_stylesheet_compat};

#[test]
fn bare_pseudo_conditions_warn_only_in_legacy_mode() {
    // Compatibility < 4.0 (legacy selector conversion): bare
    // pseudo-class conditions are unsupported; advanced mode
    // supports them silently. Bracket conditions warn in both.
    let css =
        "Button:disabledWithPrompt { color: red; }\nButton[disabled=\"true\"] { color: blue; }\n";
    let advanced = check_stylesheet(css, false, 0, "Main");
    assert!(
        !advanced
            .diags
            .iter()
            .any(|d| d.message.contains("disabledWithPrompt")),
        "{:?}",
        advanced.diags
    );
    let legacy = check_stylesheet_compat(css, false, 0, "Main", true);
    let pseudo: Vec<_> = legacy
        .diags
        .iter()
        .filter(|d| d.message.contains("disabledWithPrompt"))
        .collect();
    assert_eq!(pseudo.len(), 1, "{:?}", legacy.diags);
    assert_eq!(pseudo[0].level, CheckLevel::Warning);
    assert_eq!(pseudo[0].line, 0);
    assert!(
        pseudo[0]
            .message
            .contains("CSS selector condition type is not supported: ':disabledWithPrompt'"),
        "{}",
        pseudo[0].message
    );
    // Bracket conditions warn in both modes.
    for check in [&advanced, &legacy] {
        assert!(
            check
                .diags
                .iter()
                .any(|d| d.message.contains("condition type is not supported")),
            "{:?}",
            check.diags
        );
    }
}

#[test]
fn font_face_without_source_warns_then_errors_in_order() {
    let check = check_stylesheet(
        "@font-face {\n  fontFamily: \"NoSrcFace\";\n}\nglobal { color: red; }\n",
        false,
        0,
        "Main",
    );
    assert_eq!(check.diags.len(), 3, "{:?}", check.diags);
    assert_eq!(check.diags[0].level, CheckLevel::Warning);
    assert!(
        check.diags[0].message.contains("may shadow a device font"),
        "{}",
        check.diags[0].message
    );
    assert_eq!(check.diags[1].level, CheckLevel::Error);
    assert!(
        check.diags[1]
            .message
            .contains("was not found by family name"),
        "{}",
        check.diags[1].message
    );
    assert_eq!(check.diags[2].level, CheckLevel::Error);
    assert!(
        check.diags[2].message.contains("unable to build font"),
        "{}",
        check.diags[2].message
    );
    for diag in &check.diags {
        assert_eq!(diag.line, 2, "{diag:?}");
    }
}

#[test]
fn font_face_multi_src_rejected_with_clean_text() {
    // `cm-i-fontface-multisrc-00` shape: a multi-entry `src:` list is
    // one error at the `src:` line with clean text (no generated
    // embed name, hash suffix, or cast text).
    let check = check_stylesheet(
        "@font-face {\n  src: local(\"Arial\"), url(\"f.ttf\");\n  fontFamily: \"MultiFace\";\n}\n",
        false,
        0,
        "Main",
    );
    assert_eq!(check.diags.len(), 1, "{:?}", check.diags);
    let diag = &check.diags[0];
    assert_eq!(diag.level, CheckLevel::Error);
    assert_eq!(diag.line, 2);
    assert_eq!(
        diag.message,
        "multiple @font-face sources are not supported"
    );
}

#[test]
fn bogus_at_rule_without_terminator_reports_expected_brace() {
    let check = check_stylesheet("@bogus foo;\nButton { color: red; }\n", false, 0, "Main");
    assert!(
        check
            .diags
            .iter()
            .any(|diag| diag.message.contains("{ expected")),
        "{:?}",
        check.diags
    );
}

#[test]
fn unresolved_namespace_prefix_fails_sheet_once_at_line_minus_one() {
    // `cm-i-unclosed-00` shape: a `prefix|Type` qualifier with no matching
    // `@namespace` fails the whole sheet with a single file-level error
    // (line -1: the first source line is the excerpt), never the
    // `Error parsing stylesheet` follow-up.
    let check = check_stylesheet("s|Button { color: red;\n", false, 0, "Main");
    assert!(!check.parse_error, "{:?}", check.diags);
    assert_eq!(check.diags.len(), 1, "{:?}", check.diags);
    let diag = &check.diags[0];
    assert_eq!(diag.level, CheckLevel::Error);
    assert_eq!(diag.line, -1);
    assert!(diag.sac, "{diag:?}");
    assert_eq!(
        diag.message,
        "Unable to find resource: unresolved.namespace"
    );
}

#[test]
fn declared_namespace_prefix_resolves() {
    // The same selector with its prefix declared stays silent.
    let check = check_stylesheet(
        "@namespace s \"library://ns.adobe.com/flex/spark\";\ns|Button { color: red; }\n",
        false,
        0,
        "Main",
    );
    assert!(
        !check
            .diags
            .iter()
            .any(|diag| diag.message.contains("unresolved.namespace")),
        "{:?}",
        check.diags
    );
    assert!(!check.parse_error);
}

#[test]
fn unresolved_prefix_inside_media_reports_once() {
    // Nested rules see the top-level declarations; one bad qualifier
    // anywhere still fails the sheet exactly once.
    let check = check_stylesheet(
        "@media screen and (min-width: 100px) {\ns|Button { color: red; }\n}\n",
        false,
        0,
        "Main",
    );
    let hits: Vec<_> = check
        .diags
        .iter()
        .filter(|diag| diag.message.contains("unresolved.namespace"))
        .collect();
    assert_eq!(hits.len(), 1, "{:?}", check.diags);
    assert_eq!(hits[0].line, -1);
    assert!(!check.parse_error);
}
