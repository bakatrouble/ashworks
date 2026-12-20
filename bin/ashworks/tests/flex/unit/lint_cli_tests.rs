//! `aslint` CLI behaviour through `run_with_stdin`: stdin,
//! files, directories, rule selection, `--list-rules`, and the
//! 0/1/2 exit-code contract (clean / findings / parse-or-fatal).

use super::fmt_lint_support::run_lint_with_stdin as run_with_stdin;
use std::io::Cursor;
use std::path::PathBuf;
use std::process::ExitCode;

fn run(args: &[&str], stdin: &str) -> (ExitCode, String, String) {
    let mut input = Cursor::new(stdin.as_bytes().to_vec());
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let cli_args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let code = run_with_stdin(&cli_args, &mut input, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aslint-cli-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn stdin_clean_findings_and_parse_exit_codes() {
    let (code, out, err) = run(&["-"], "var a = 1;\n");
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(out, "");
    let (code, out, _) = run(&["-"], "var a = 0123;\n");
    assert_eq!(code, ExitCode::from(1));
    assert_eq!(
        out,
        "<stdin>:1:9: no-leading-zero: Must remove leading zeros from numeric literal '0123'\n"
    );
    let (code, out, _) = run(&["-"], "package {\n");
    assert_eq!(code, ExitCode::from(2));
    assert!(out.contains(": parse-error: "), "{out}");
}

#[test]
fn disable_enable_and_unknown_rules() {
    let (code, out, _) = run(&["--disable", "no-leading-zero", "-"], "var a = 0123;\n");
    assert_eq!(code, ExitCode::from(0));
    assert_eq!(out, "");
    let (code, out, _) = run(
        &["--disable=no-leading-zero,no-with", "-"],
        "with (o) { var a = 0123; }\n",
    );
    assert_eq!(code, ExitCode::from(0));
    assert_eq!(out, "");
    // Disables win over enables for the same rule.
    let (code, _, _) = run(
        &["--enable", "no-with", "--disable", "no-with", "-"],
        "with (o) {}\n",
    );
    assert_eq!(code, ExitCode::from(0));
    let (code, _, err) = run(&["--disable", "bogus-rule", "-"], "var a = 1;\n");
    assert_eq!(code, ExitCode::from(2));
    assert!(err.contains("unknown rule 'bogus-rule'"), "{err}");
    assert!(err.contains("no-with"), "{err}");
}

#[test]
fn list_rules_reports_effective_state() {
    let (code, out, _) = run(&["--list-rules"], "");
    assert_eq!(code, ExitCode::from(0));
    assert_eq!(out.lines().count(), 44);
    assert!(out.contains("no-with: enabled"), "{out}");
    assert!(out.contains("no-trace: disabled"), "{out}");
    let (code, out, _) = run(&["--list-rules", "--disable", "no-with"], "");
    assert_eq!(code, ExitCode::from(0));
    assert!(out.contains("no-with: disabled"), "{out}");
    let (code, _, err) = run(&[], "");
    assert_eq!(code, ExitCode::from(2));
    assert!(err.contains("at least one PATH"), "{err}");
}

#[test]
fn files_are_read_only_and_ordered_by_input() {
    let dir = scratch("files");
    let b = dir.join("B.as");
    let a = dir.join("A.as");
    std::fs::write(&b, "var b = 0123;\n").unwrap();
    std::fs::write(&a, "with (o) {}\n").unwrap();
    // Input order wins over alphabetical order.
    let (code, out, err) = run(&[b.to_str().unwrap(), a.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(1), "{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(lines[0].starts_with(b.to_str().unwrap()), "{out}");
    assert!(lines[1].starts_with(a.to_str().unwrap()), "{out}");
    // Read-only: inputs unchanged.
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "var b = 0123;\n");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "with (o) {}\n");
    let (code, out, _) = run(&[a.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(1));
    assert!(out.contains(":1:1: no-with: "), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parse_failure_in_one_file_does_not_stop_others() {
    let dir = scratch("mixed");
    let bad = dir.join("Bad.as");
    let dirty = dir.join("Dirty.as");
    std::fs::write(&bad, "package {\n").unwrap();
    std::fs::write(&dirty, "var a = 0123;\n").unwrap();
    let (code, out, _) = run(&[bad.to_str().unwrap(), dirty.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(2));
    assert!(out.contains("Bad.as"), "{out}");
    assert!(out.contains("parse-error"), "{out}");
    assert!(out.contains("no-leading-zero"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn directories_walk_as_files_and_mxml_rules() {
    let dir = scratch("walk");
    let nested = dir.join("sub");
    std::fs::create_dir_all(&nested).unwrap();
    let inside = nested.join("In.as");
    let mxml = dir.join("App.mxml");
    std::fs::write(&inside, "with (o) {}\n").unwrap();
    std::fs::write(&mxml, "<s:Application xmlns:s=\"urn:s\" width=\"\"/>\n").unwrap();
    let (code, out, err) = run(&[dir.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(1), "{err}");
    assert!(out.contains("In.as"), "{out}");
    // .mxml files join directory walks (clean under the
    // defaults: the MXML rules are default-off).
    assert!(!out.contains("App.mxml"), "{out}");
    let (code, out, err) = run(&["--enable", "mxml-empty-attr", dir.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(1), "{err}");
    assert!(out.contains("App.mxml"), "{out}");
    assert!(out.contains("mxml-empty-attr"), "{out}");
    // An explicit .mxml path lints as MXML, not as AS.
    let (code, out, err) = run(&["--enable", "mxml-empty-attr", mxml.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(1), "{err}");
    assert!(out.contains("mxml-empty-attr"), "{out}");
    let missing = dir.join("Nope.as");
    let (code, _, err) = run(&[missing.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(2));
    assert!(err.contains("no such file"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
