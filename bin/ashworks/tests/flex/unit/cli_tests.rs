//! CLI behaviour through `run_with_stdin`: stdout mode, `--check`,
//! `--list-files`, `--write-files`, stdin, and refusals.

use super::fmt_lint_support::run_format_with_stdin as run_with_stdin;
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
    let dir = std::env::temp_dir().join(format!("asformat-cli-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn stdin_mode_formats_to_stdout() {
    let (code, out, err) = run(&["-"], "var a=1;\n");
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(out, "var a = 1;\n");
    let (code, out, _) = run(&["--check", "-"], "var a = 1;\n");
    assert_eq!(code, ExitCode::from(0));
    assert_eq!(out, "");
    let (code, _, _) = run(&["--check", "-"], "var a=1;\n");
    assert_eq!(code, ExitCode::from(1));
}

#[test]
fn single_file_stdout_check_and_list() {
    let dir = scratch("single");
    let file = dir.join("A.as");
    std::fs::write(&file, "var a=1;\n").unwrap();
    let path = file.to_str().unwrap();
    let (code, out, err) = run(&[path], "");
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(out, "var a = 1;\n");
    // --check reports (via exit code) without writing.
    let (code, out, _) = run(&["--check", path], "");
    assert_eq!(code, ExitCode::from(1));
    assert_eq!(out, "");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "var a=1;\n");
    // --list-files names the dirty file.
    let (code, out, _) = run(&["--list-files", "--check", path], "");
    assert_eq!(code, ExitCode::from(1));
    assert_eq!(out, format!("{path}\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn write_files_rewrites_and_directory_walks_as_files() {
    let dir = scratch("write");
    let nested = dir.join("sub");
    std::fs::create_dir_all(&nested).unwrap();
    let a = dir.join("A.as");
    let b = nested.join("B.as");
    let skipped = dir.join("C.mxml");
    std::fs::write(&a, "var a=1;\n").unwrap();
    std::fs::write(&b, "var b = 2;\n").unwrap();
    std::fs::write(
        &skipped,
        "<fx:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\"/>\n",
    )
    .unwrap();
    let (code, _, err) = run(&["--write-files", dir.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(0), "{err}");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "var a = 1;\n");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "var b = 2;\n");
    // A clean tree now passes --check.
    let (code, _, _) = run(&["--check", dir.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mxml_and_parse_errors_are_refused() {
    let dir = scratch("refuse");
    // `.mxml` formats (genco-xml path); other extensions refuse.
    let txt = dir.join("notes.txt");
    std::fs::write(&txt, "<s:Application/>\n").unwrap();
    let (code, _, err) = run(&[txt.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(1));
    assert!(err.contains("unsupported"), "{err}");

    let bad = dir.join("Bad.as");
    std::fs::write(&bad, "package {\n").unwrap();
    let (code, _, err) = run(&[bad.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(1));
    assert!(err.contains("Bad.as"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multiple_files_without_mode_flags_is_an_error() {
    let dir = scratch("multi");
    let a = dir.join("A.as");
    let b = dir.join("B.as");
    std::fs::write(&a, "var a = 1;\n").unwrap();
    std::fs::write(&b, "var b = 2;\n").unwrap();
    let (code, _, err) = run(&[a.to_str().unwrap(), b.to_str().unwrap()], "");
    assert_eq!(code, ExitCode::from(1));
    assert!(err.contains("--write-files"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
