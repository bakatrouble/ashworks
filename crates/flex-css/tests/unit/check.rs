//! Regression tests for stylesheet validation (`check_stylesheet`).

use flex_css::{CheckLevel, check_stylesheet};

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
