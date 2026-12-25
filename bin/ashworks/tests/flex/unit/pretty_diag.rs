//! Modern `flex` diagnostics: pretty is the
//! default rendering (source snippets, no color off-tty),
//! `short` is the one-line form, spanless diagnostics fall
//! back to short, and explicit `text` keeps the legacy
//! pipeline bytes (parity-pinned by the equivalence suites).

use super::{exit_n, flex_base, run_flex, scratch, write_file};

fn two_import_fixture(name: &str) -> (std::path::PathBuf, String) {
    let dir = scratch(name);
    let src = write_file(
        &dir,
        "T.as",
        "package {\nimport a.B;\nimport c.D;\npublic class T {}\n}\n",
    );
    (dir, src.to_string_lossy().into_owned())
}

#[test]
fn default_check_renders_pretty_golden() {
    let (dir, src_arg) = two_import_fixture("pretty-default");
    let path = src_arg.clone();
    let mut args = flex_base(&dir, "check");
    args.push(src_arg);
    let (code, _out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 2, "stderr: {err}");
    assert_eq!(
        err,
        format!(
            "error[unresolved-import]: Definition a:B could not be found.\n  \u{256d}\u{25b8} {path}:2:8\n  \u{2502}\n2 \u{2502} import a.B;\n  \u{2570}\u{2574}       \u{2501}\nerror[unresolved-import]: Definition c:D could not be found.\n  \u{256d}\u{25b8} {path}:3:8\n  \u{2502}\n3 \u{2502} import c.D;\n  \u{2570}\u{2574}       \u{2501}\n"
        )
    );
    assert!(
        !err.contains('\u{1b}'),
        "non-tty output carries no color: {err:?}"
    );
}

#[test]
fn short_format_exact_lines() {
    let (dir, src_arg) = two_import_fixture("pretty-short");
    let path = src_arg.clone();
    let mut args = flex_base(&dir, "check");
    args.push("--diagnostics-format=short".to_string());
    args.push(src_arg);
    let (code, _out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 2, "stderr: {err}");
    assert_eq!(
        err,
        format!(
            "{path}:2:9: error[unresolved-import]: Definition a:B could not be found.\n{path}:3:9: error[unresolved-import]: Definition c:D could not be found.\n"
        )
    );
}

#[test]
fn explicit_pretty_matches_default_and_text_is_legacy() {
    let (dir, src_arg) = two_import_fixture("pretty-explicit");
    let mut default_args = flex_base(&dir, "check");
    default_args.push(src_arg.clone());
    let (_, _, default_err) = run_flex(&default_args);

    let mut pretty_args = flex_base(&dir, "check");
    pretty_args.push("--diagnostics-format=pretty".to_string());
    pretty_args.push(src_arg.clone());
    let (code, _, pretty_err) = run_flex(&pretty_args);
    assert_eq!(exit_n(code), 2);
    assert_eq!(pretty_err, default_err, "explicit pretty == default");

    let mut text_args = flex_base(&dir, "check");
    text_args.push("--diagnostics-format=text".to_string());
    text_args.push(src_arg);
    let (code, _, text_err) = run_flex(&text_args);
    assert_eq!(exit_n(code), 2);
    assert!(
        text_err.contains(": col: 9 Error: Definition a:B could not be found."),
        "legacy text shape: {text_err}"
    );
    assert!(
        !text_err.contains('\u{256d}'),
        "no snippet graphics: {text_err}"
    );
}

#[test]
fn bare_syntax_error_names_the_offending_text() {
    let dir = scratch("pretty-bare-syntax");
    let src = write_file(
        &dir,
        "T.as",
        "package {\npublic class T {\nfunction f(): void {\n\u{a7}\u{a7}pop();\n}\n}\n}\n",
    );
    let mut args = flex_base(&dir, "check");
    args.push(src.to_string_lossy().into_owned());
    let (code, _out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 2, "stderr: {err}");
    assert!(
        err.contains("error[unexpected-character]: Syntax error."),
        "message and code kept: {err}"
    );
    assert!(err.contains("unexpected `\u{a7}`"), "label added: {err}");
    assert!(
        err.contains("decompiler placeholders"),
        "placeholder note: {err}"
    );
}

#[test]
fn bare_syntax_error_text_format_is_legacy() {
    let dir = scratch("pretty-bare-syntax-text");
    let src = write_file(
        &dir,
        "T.as",
        "package {\npublic class T {\nfunction f(): void {\n\u{a7}\u{a7}pop();\n}\n}\n}\n",
    );
    let path = src.to_string_lossy().into_owned();
    let mut args = flex_base(&dir, "check");
    args.push("--diagnostics-format=text".to_string());
    args.push(path.clone());
    let (code, _out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 2, "stderr: {err}");
    assert_eq!(
        err,
        format!(
            "{path}(4): col: 1 Error: Syntax error.\n\n\u{a7}\u{a7}pop();\n^\n\n{path}(4): col: 2 Error: Syntax error.\n\n\u{a7}\u{a7}pop();\n ^\n"
        )
    );
}

#[test]
fn semantic_error_renders_typed_code_and_text_is_legacy() {
    let dir = scratch("semantic-code");
    let src = write_file(
        &dir,
        "U.as",
        "package {\npublic class U {\npublic function U() {\n  var v = nope;\n}\n}\n}\n",
    );
    let path = src.to_string_lossy().into_owned();
    let mut pretty_args = flex_base(&dir, "check");
    pretty_args.push(path.clone());
    let (code, _out, err) = run_flex(&pretty_args);
    assert_eq!(exit_n(code), 1, "stderr: {err}");
    assert!(
        err.contains("error[unfound-property]: Access of undefined property nope."),
        "typed code/message: {err}"
    );
    assert!(
        err.contains("\u{2501}\u{2501}\u{2501}\u{2501}"),
        "span: {err}"
    );

    let mut text_args = flex_base(&dir, "check");
    text_args.push("--diagnostics-format=text".to_string());
    text_args.push(path.clone());
    let (code, _out, err) = run_flex(&text_args);
    assert_eq!(exit_n(code), 1, "stderr: {err}");
    assert_eq!(
        err,
        format!(
            "{path}(4): col: 11 Error: Access of undefined property nope.\n\n  var v = nope;\n          ^\n"
        )
    );
}

#[test]
fn spanless_diagnostic_falls_back_to_short_in_pretty() {
    // A missing input file carries no source line to
    // snippet: pretty mode degrades to the short line.
    let dir = scratch("pretty-spanless");
    let missing = dir.join("Missing.as").to_string_lossy().into_owned();
    let mut args = flex_base(&dir, "check");
    args.push(missing);
    let (code, _out, err) = run_flex(&args);
    assert_eq!(exit_n(code), 1, "stderr: {err}");
    assert!(
        !err.contains('\u{256d}'),
        "no snippet without source: {err}"
    );
    assert!(err.starts_with("error"), "short-form line: {err}");
    assert!(err.contains("cannot read"), "message kept: {err}");
}
