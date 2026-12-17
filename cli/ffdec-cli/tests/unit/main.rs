//! In-process `ffdec_cli::run` tests over synthetic
//! SWFs: check statuses + JSON shape + exit codes,
//! XFL decompile round-trip through the flex-xfl
//! reader, AS3 export files, missing-file exit 2, and
//! a help-text stability check.

mod fixtures;

use std::process::ExitCode;

use fixtures::{garbage_bytes, minimal_timeline_swf, swf_with_abc, swf_without_abc, temp_dir};

fn run(args: &[&str]) -> (ExitCode, String, String) {
    let owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = ffdec_cli::run(&owned, &mut stdout, &mut stderr);
    (code, stdout, stderr)
}

#[allow(clippy::unwrap_used, reason = "test fixtures are tiny and local")]
fn write_swf(dir: &std::path::Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

#[allow(clippy::unwrap_used, reason = "test assertions parse our own JSON")]
fn json_line(stdout: &str) -> serde_json::Value {
    assert_eq!(
        stdout.lines().count(),
        1,
        "exactly one JSON line: {stdout:?}"
    );
    serde_json::from_str(stdout).unwrap()
}

#[test]
fn check_ok_json_shape_and_exit() {
    let dir = temp_dir("check-ok");
    let bytes = swf_with_abc(false);
    let path = write_swf(&dir, "ok.swf", &bytes);
    let path_str = path.display().to_string();

    let (code, stdout, stderr) = run(&["check", &path_str, "--json", "--threads", "2"]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let json = json_line(&stdout);
    assert_eq!(json["file"], path_str);
    assert_eq!(json["bytes"], bytes.len());
    assert_eq!(json["status"], "ok");
    assert_eq!(json["bodies"], 3);
    assert_eq!(json["failures"], serde_json::json!([]));

    // Human mode: one summary line, same verdict.
    let (code, stdout, _) = run(&["check", &path_str]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(stdout.lines().count(), 1, "{stdout:?}");
    assert!(stdout.starts_with("check: ok "), "{stdout:?}");
    assert!(stdout.contains("bodies=3"), "{stdout:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_no_abc_exit_zero() {
    let dir = temp_dir("check-noabc");
    let path = write_swf(&dir, "noabc.swf", &swf_without_abc());
    let path_str = path.display().to_string();

    let (code, stdout, _) = run(&["check", &path_str, "--json"]);
    assert_eq!(code, ExitCode::SUCCESS, "no-abc exits 0: {stdout:?}");
    let json = json_line(&stdout);
    assert_eq!(json["status"], "no-abc");
    assert_eq!(json["bodies"], 0);
    assert_eq!(json["failures"], serde_json::json!([]));

    let (code, stdout, _) = run(&["check", &path_str]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(stdout.contains("check: no-abc"), "{stdout:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_parse_error_exit_one() {
    let dir = temp_dir("check-parse");
    let path = write_swf(&dir, "garbage.swf", &garbage_bytes());
    let path_str = path.display().to_string();

    let (code, stdout, _) = run(&["check", &path_str, "--json"]);
    assert_eq!(code, ExitCode::from(1));
    let json = json_line(&stdout);
    assert_eq!(json["status"], "parse-error");
    assert_eq!(json["bodies"], 0);
    let failures = json["failures"].as_array().expect("failures array");
    assert_eq!(failures.len(), 1, "{json:?}");
    assert!(
        failures[0]["error"].as_str().is_some_and(|e| !e.is_empty()),
        "{json:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_body_errors_exit_one() {
    let dir = temp_dir("check-body-errors");
    let path = write_swf(&dir, "broken.swf", &swf_with_abc(true));
    let path_str = path.display().to_string();

    let (code, stdout, stderr) = run(&["check", &path_str, "--json", "--threads", "4"]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    let json = json_line(&stdout);
    assert_eq!(json["status"], "body-errors", "{json:?}");
    assert_eq!(json["bodies"], 3, "{json:?}");
    let failures = json["failures"].as_array().expect("failures array");
    assert_eq!(failures.len(), 1, "{json:?}");
    assert_eq!(failures[0]["body"], 1, "{json:?}");
    assert_eq!(failures[0]["method"], 1, "{json:?}");
    assert!(
        failures[0]["error"].as_str().is_some_and(|e| !e.is_empty()),
        "{json:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn decompile_produces_parseable_xfl() {
    let dir = temp_dir("decompile");
    let path = write_swf(&dir, "movie.swf", &minimal_timeline_swf());
    let out = dir.join("movie.xfl");
    let (code, stdout, stderr) = run(&[
        "decompile",
        &path.display().to_string(),
        "--output",
        &out.display().to_string(),
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stdout.contains("timelines:"), "{stdout:?}");
    assert!(stdout.contains("symbols:"), "{stdout:?}");

    let package = flex_xfl::XflPackage::open(&out).expect("flex-xfl opens the package");
    let document = package
        .parse_document()
        .expect("flex-xfl parses DOMDocument");
    assert_eq!(document.timelines.len(), 1, "{document:?}");
    let labels = &document.timelines[0].layers;
    assert!(
        labels.iter().any(|layer| {
            layer
                .frames
                .iter()
                .any(|frame| frame.label.as_deref() == Some("start"))
        }),
        "frame label survives: {document:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_as3_writes_as_files() {
    let dir = temp_dir("export-as3");
    let path = write_swf(&dir, "clip.swf", &swf_with_abc(false));
    let out = dir.join("scripts");
    let (code, stdout, stderr) = run(&[
        "export-as3",
        &path.display().to_string(),
        "--output",
        &out.display().to_string(),
        "--threads",
        "2",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stdout.contains("exported"), "{stdout:?}");

    let foo = std::fs::read_to_string(out.join("pack/Foo.as")).expect("pack/Foo.as written");
    assert!(foo.contains("package pack"), "{foo:?}");
    assert!(foo.contains("function Foo"), "{foo:?}");
    let main = std::fs::read_to_string(out.join("pack/Main.as")).expect("pack/Main.as written");
    assert!(main.contains("function Main"), "{main:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_file_exits_two() {
    let missing = temp_dir("missing").join("nope.swf");
    let missing_str = missing.display().to_string();

    let (code, _, stderr) = run(&["check", &missing_str]);
    assert_eq!(code, ExitCode::from(2));
    assert!(stderr.contains("cannot read"), "{stderr:?}");

    let (code, _, stderr) = run(&[
        "decompile",
        &missing_str,
        "--output",
        "/tmp/opencode/ffdec-nowhere",
    ]);
    assert_eq!(code, ExitCode::from(2));
    assert!(stderr.contains("cannot read"), "{stderr:?}");

    let (code, _, stderr) = run(&[
        "export-as3",
        &missing_str,
        "--output",
        "/tmp/opencode/ffdec-nowhere",
    ]);
    assert_eq!(code, ExitCode::from(2));
    assert!(stderr.contains("cannot read"), "{stderr:?}");
}

#[test]
fn help_first_lines_stable() {
    let (code, stdout, _) = run(&["--help"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(
        stdout.starts_with("Decompile Flash SWF files (ffdec-lib port)"),
        "first line: {stdout:?}"
    );
    assert!(stdout.contains("Usage: ffdec"), "{stdout:?}");
    for sub in ["decompile", "check", "export-as3"] {
        assert!(stdout.contains(sub), "missing {sub}: {stdout:?}");
    }

    let (code, stdout, _) = run(&["check", "--help"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(stdout.contains("--json"), "{stdout:?}");
    assert!(stdout.contains("--threads"), "{stdout:?}");
}
