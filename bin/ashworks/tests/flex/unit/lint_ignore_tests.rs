//! Slice-5 `ignore-parsing-problems`: Royale code default is
//! `false` (docs page claims `true`; code wins — see the doc
//! §7 addendum). Library: `LintOptions::ignore_parsing_problems`
//! turns a parse failure into an empty result. CLI/config:
//! element and `--ignore-parsing-problems[=true|false]` with
//! CLI > local > explicit > default precedence. Suppression
//! directives never suppress parse failures themselves.

use super::fmt_lint_support::run_lint_with_stdin_in_dir as run_with_stdin_in_dir;
use flex_lint::{LintOptions, RuleId, lint_source};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const BROKEN: &str = "package {\n";

fn ignore_on() -> LintOptions {
    LintOptions {
        ignore_parsing_problems: true,
        ..LintOptions::default()
    }
}

#[test]
fn library_default_is_false_and_broken_source_fails() {
    assert!(!LintOptions::default().ignore_parsing_problems);
    assert!(!LintOptions::only(&[RuleId::NoWith]).ignore_parsing_problems);
    // Absent/false: current behaviour — a parse failure.
    let err = lint_source(BROKEN, &LintOptions::default()).unwrap_err();
    assert_eq!(err.diagnostic().rule_name(), "parse-error");
    let err = lint_source(
        BROKEN,
        &LintOptions {
            ignore_parsing_problems: false,
            ..LintOptions::default()
        },
    )
    .unwrap_err();
    assert_eq!(err.diagnostic().rule_name(), "parse-error");
}

#[test]
fn library_ignore_true_broken_source_lints_clean() {
    let diags = lint_source(BROKEN, &ignore_on()).unwrap();
    assert!(diags.is_empty(), "{diags:?}");
    // Lex failures are ignored too, not just parser failures.
    assert!(
        lint_source("var s = \"abc;\n", &ignore_on())
            .unwrap()
            .is_empty()
    );
    // Parseable sources are unaffected: findings still fire.
    let diags = lint_source("with (o) {}\n", &ignore_on()).unwrap();
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].rule, Some(RuleId::NoWith));
}

#[test]
fn directives_never_suppress_parse_failures_under_either_setting() {
    // Slice-3 pin, restated for the new option: the directive
    // alone (ignore off) still surfaces the parse failure.
    let src = "// @linter:off\npackage {\n";
    assert!(lint_source(src, &LintOptions::default()).is_err());
    // With ignore on, the empty result comes from the option,
    // with or without directives present.
    assert!(lint_source(src, &ignore_on()).unwrap().is_empty());
    assert!(lint_source(BROKEN, &ignore_on()).unwrap().is_empty());
}

fn run(dir: &Path, args: &[&str], stdin: &str) -> (ExitCode, String, String) {
    let mut input = Cursor::new(stdin.as_bytes().to_vec());
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let cli_args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let code = run_with_stdin_in_dir(&cli_args, &mut input, &mut out, &mut err, dir);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aslint-ignore-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.display().to_string()
}

#[test]
fn cli_flag_bare_and_equals_forms_ignore_broken_stdin() {
    let dir = scratch("flag");
    for args in [
        &["--ignore-parsing-problems", "-"][..],
        &["--ignore-parsing-problems=true", "-"][..],
    ] {
        let (code, out, err) = run(&dir, args, BROKEN);
        assert_eq!(code, ExitCode::from(0), "{args:?}: {err}");
        assert_eq!(out, "", "{args:?}");
    }
    let (code, out, _) = run(&dir, &["--ignore-parsing-problems=false", "-"], BROKEN);
    assert_eq!(code, ExitCode::from(2), "{out}");
    assert!(out.contains(": parse-error: "), "{out}");
    let (code, out, _) = run(&dir, &["-"], BROKEN);
    assert_eq!(code, ExitCode::from(2), "{out}");
    assert!(out.contains(": parse-error: "), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_element_on_off_and_cli_precedence() {
    let dir = scratch("config");
    let on = write(
        &dir,
        "on.xml",
        "<aslint-config><ignore-parsing-problems>true</ignore-parsing-problems></aslint-config>\n",
    );
    let (code, out, err) = run(&dir, &["--load-config", &on, "-"], BROKEN);
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(out, "");
    // CLI =false beats config true.
    let (code, out, _) = run(
        &dir,
        &["--load-config", &on, "--ignore-parsing-problems=false", "-"],
        BROKEN,
    );
    assert_eq!(code, ExitCode::from(2), "{out}");
    assert!(out.contains(": parse-error: "), "{out}");
    // Config false, CLI bare flag wins the other way.
    let off = write(
        &dir,
        "off.xml",
        "<aslint-config><ignore-parsing-problems>false</ignore-parsing-problems></aslint-config>\n",
    );
    let (code, out, _) = run(
        &dir,
        &["--load-config", &off, "--ignore-parsing-problems", "-"],
        BROKEN,
    );
    assert_eq!(code, ExitCode::from(0), "{out}");
    assert_eq!(out, "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn local_config_element_and_later_explicit_file_win() {
    let dir = scratch("local");
    write(
        &dir,
        "aslint-config.xml",
        "<aslint-config><ignore-parsing-problems>true</ignore-parsing-problems></aslint-config>\n",
    );
    // Local discovery alone (no explicit file, no flag).
    let (code, out, _) = run(&dir, &["-"], BROKEN);
    assert_eq!(code, ExitCode::from(0), "{out}");
    assert_eq!(out, "");
    // Explicit files load before local, so a local `false`
    // replaces an explicit `true`.
    let on = write(
        &dir,
        "on.xml",
        "<aslint-config><ignore-parsing-problems>true</ignore-parsing-problems></aslint-config>\n",
    );
    write(
        &dir,
        "aslint-config.xml",
        "<aslint-config><ignore-parsing-problems>false</ignore-parsing-problems></aslint-config>\n",
    );
    let (code, out, _) = run(&dir, &["--load-config", &on, "-"], BROKEN);
    assert_eq!(code, ExitCode::from(2), "{out}");
    assert!(out.contains(": parse-error: "), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bad_boolean_and_duplicate_are_fatal_like_slice4() {
    let dir = scratch("bad");
    for (name, text, needle) in [
        (
            "badbool.xml",
            "<aslint-config><ignore-parsing-problems>yes</ignore-parsing-problems></aslint-config>\n",
            "invalid boolean value 'yes' for 'ignore-parsing-problems'",
        ),
        (
            "dup.xml",
            "<aslint-config><ignore-parsing-problems>true</ignore-parsing-problems><ignore-parsing-problems>false</ignore-parsing-problems></aslint-config>\n",
            "duplicate element 'ignore-parsing-problems'",
        ),
    ] {
        let path = write(&dir, name, text);
        let (code, out, err) = run(&dir, &["--load-config", &path, "-"], BROKEN);
        assert_eq!(code, ExitCode::from(2), "{name}: {err}");
        assert_eq!(out, "", "{name}");
        assert!(err.contains(needle), "{name}: {err}");
    }
    // A bad CLI boolean value is a CLI error (exit 2), clap-side.
    let (code, _, err) = run(&dir, &["--ignore-parsing-problems=yes", "-"], BROKEN);
    assert_eq!(code, ExitCode::from(2), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ignore_true_skips_broken_file_but_lints_others() {
    let dir = scratch("files");
    let bad = write(&dir, "Bad.as", BROKEN);
    let dirty = write(&dir, "Dirty.as", "var a = 0123;\n");
    let cfg = write(
        &dir,
        "c.xml",
        "<aslint-config><ignore-parsing-problems>true</ignore-parsing-problems></aslint-config>\n",
    );
    let (code, out, _) = run(&dir, &["--load-config", &cfg, &bad, &dirty], "");
    assert_eq!(code, ExitCode::from(1), "{out}");
    assert!(out.contains("Dirty.as"), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}");
    assert!(!out.contains("Bad.as"), "{out}");
    assert!(!out.contains("parse-error"), "{out}");
    // Without ignore: Bad.as forces exit 2, Dirty still reported.
    let (code, out, _) = run(
        &dir,
        &[
            "--load-config",
            &cfg,
            "--ignore-parsing-problems=false",
            &bad,
            &dirty,
        ],
        "",
    );
    assert_eq!(code, ExitCode::from(2), "{out}");
    assert!(out.contains("parse-error"), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}
