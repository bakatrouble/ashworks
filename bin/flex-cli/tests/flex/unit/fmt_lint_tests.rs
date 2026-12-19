//! `flex fmt` / `flex lint` delegation (FLEX-301): the
//! subcommands reach the `flex-format` / `flex-lint`
//! library runners with the standalone `asformat`/`aslint`
//! options, exit codes and output. Hand-written expected
//! texts (formatter rules: indent by brace depth, never
//! join/split lines), not recomputed via the libraries.

use super::{exit_n, run_flex, scratch};

const DIRTY_AS: &str =
    "package {\npublic class A {\npublic function f():void {\nvar x = 1;\n}\n}\n}\n";
const FORMATTED_AS: &str = "package {\n\tpublic class A {\n\t\tpublic function f(): void {\n\t\t\tvar x = 1;\n\t\t}\n\t}\n}\n";
const FORMATTED_SPACES2_AS: &str = "package {\n  public class A {\n    public function f(): void {\n      var x = 1;\n    }\n  }\n}\n";
const LINT_CLEAN_AS: &str = FORMATTED_AS;
const LINT_DIRTY_AS: &str = "package {\n\tpublic class A {\n\t\tpublic function f():void {\n\t\t\tvar x = 1;;\n\t\t}\n\t}\n}\n";

fn write(dir: &std::path::Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("write fixture");
    path.to_string_lossy().into_owned()
}

#[test]
fn fmt_file_stdout_check_and_write_files() {
    let dir = scratch("fmt-basic");
    let file = write(&dir, "A.as", DIRTY_AS);

    let (code, out, err) = run_flex(&["fmt".into(), file.clone()]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert_eq!(out, FORMATTED_AS);
    assert!(err.is_empty(), "stderr: {err}");

    let (code, out, err) = run_flex(&["fmt".into(), "--check".into(), file.clone()]);
    assert_eq!(exit_n(code), 1, "stdout: {out}");
    assert!(out.is_empty(), "stdout: {out}");
    assert!(err.is_empty(), "stderr: {err}");

    // `--list-files` alone also prints the formatted text
    // (standalone semantics); paired with `--check` only the
    // differing path is listed, exit 1.
    let (code, out, err) = run_flex(&[
        "fmt".into(),
        "--list-files".into(),
        "--check".into(),
        file.clone(),
    ]);
    assert_eq!(exit_n(code), 1, "stdout: {out}");
    assert_eq!(out, format!("{file}\n"));
    assert!(err.is_empty(), "stderr: {err}");

    let (code, _out, err) = run_flex(&["fmt".into(), "--write-files".into(), file.clone()]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert_eq!(
        std::fs::read_to_string(&file).expect("read back"),
        FORMATTED_AS
    );

    let (code, _out, _err) = run_flex(&["fmt".into(), "--check".into(), file]);
    assert_eq!(exit_n(code), 0);
}

#[test]
fn fmt_spacing_options() {
    let dir = scratch("fmt-spaces");
    let file = write(&dir, "A.as", DIRTY_AS);
    let (code, out, err) = run_flex(&[
        "fmt".into(),
        "--use-spaces".into(),
        "--tab-size".into(),
        "2".into(),
        file,
    ]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert_eq!(out, FORMATTED_SPACES2_AS);
}

#[test]
fn fmt_parse_failure_is_exit_1() {
    let dir = scratch("fmt-bad");
    let file = write(&dir, "Bad.as", "package {\npublic class A {\n");
    let (code, out, err) = run_flex(&["fmt".into(), file.clone()]);
    assert_eq!(exit_n(code), 1, "stdout: {out}");
    assert!(out.is_empty(), "stdout: {out}");
    assert!(err.contains(&file), "stderr: {err}");
}

#[test]
fn lint_clean_dirty_and_parse_failure_exit_codes() {
    let dir = scratch("lint-basic");
    let clean = write(&dir, "Clean.as", LINT_CLEAN_AS);
    let (code, out, err) = run_flex(&["lint".into(), clean]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.is_empty(), "stdout: {out}");
    assert!(err.is_empty(), "stderr: {err}");

    let dirty = write(&dir, "Dirty.as", LINT_DIRTY_AS);
    let (code, out, err) = run_flex(&["lint".into(), dirty.clone()]);
    assert_eq!(exit_n(code), 1, "stderr: {err}");
    assert!(out.contains("empty-statement"), "stdout: {out}");
    assert!(out.contains(&dirty), "stdout: {out}");
    assert!(err.is_empty(), "stderr: {err}");

    let bad = write(&dir, "Bad.as", "package {\npublic class A {\n");
    let (code, out, _err) = run_flex(&["lint".into(), bad]);
    assert_eq!(exit_n(code), 2, "stdout: {out}");
    assert!(out.contains("parse-error"), "stdout: {out}");
}

#[test]
fn lint_disable_and_list_rules() {
    let dir = scratch("lint-rules");
    let dirty = write(&dir, "Dirty.as", LINT_DIRTY_AS);

    let (code, out, _err) = run_flex(&["lint".into(), "--list-rules".into()]);
    assert_eq!(exit_n(code), 0);
    assert!(out.contains("empty-statement: enabled"), "stdout: {out}");
    assert!(out.contains("class-name: disabled"), "stdout: {out}");

    let (code, out, err) = run_flex(&[
        "lint".into(),
        "--disable".into(),
        "empty-statement".into(),
        dirty,
    ]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(out.is_empty(), "stdout: {out}");
}

#[test]
fn fmt_and_lint_help_surface() {
    let (code, out, err) = run_flex(&["fmt".into(), "--help".into()]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(err.is_empty(), "stderr: {err}");
    assert!(out.contains("Usage: flex fmt"), "stdout: {out}");
    for flag in ["--write-files", "--check", "--use-spaces", "--load-config"] {
        assert!(out.contains(flag), "fmt help missing {flag}: {out}");
    }

    let (code, out, err) = run_flex(&["lint".into(), "--help".into()]);
    assert_eq!(exit_n(code), 0, "stderr: {err}");
    assert!(err.is_empty(), "stderr: {err}");
    assert!(out.contains("Usage: flex lint"), "stdout: {out}");
    for flag in ["--enable", "--disable", "--list-rules", "--load-config"] {
        assert!(out.contains(flag), "lint help missing {flag}: {out}");
    }
}

#[test]
fn translate_rejects_fmt_and_lint() {
    for sub in ["fmt", "lint"] {
        let owned = vec![sub.to_string(), "A.as".to_string()];
        assert!(
            flex_cli::flex::translate(&owned).is_err(),
            "{sub} must have no mxmlc argv"
        );
    }
}
