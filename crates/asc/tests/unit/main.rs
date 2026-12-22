//! `flex-asc` library entry tests: the argv-free
//! kit contract — typed `(filespec, Options)` jobs in,
//! `ExitCode` out — exercised directly, without the legacy
//! binary's argv grammar. The grammar/exit-code surface
//! stays covered by `flex-sdk-cli`'s `unit-asc` suite over
//! the real `asc` binary.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::ffi::OsString;
use std::path::PathBuf;

use ash_asc::Options;
use ash_cli_kit::{ExitCode, Invocation};

/// Temp directory removed on drop (runtime lookup only —
/// no compile-time-baked checkout paths).
struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("flex-asc-unit-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("src")).expect("scratch src");
        Self { path }
    }

    fn write_src(&self, name: &str, text: &str) -> String {
        let file = self.path.join("src").join(name);
        std::fs::write(&file, text).expect("write src");
        file.to_string_lossy().into_owned()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn run_jobs(files: &[(String, Options)]) -> (ExitCode, String, String) {
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let mut inv = Invocation::new(Vec::<OsString>::new(), &mut out, &mut err);
    let code = ash_asc::run(&mut inv, files);
    drop(inv);
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

#[test]
fn kit_run_compiles_good_file() {
    let temp = TempDir::new("good");
    let display = temp.write_src("Good.as", "var x = 1;\n");
    let (code, stdout, stderr) = run_jobs(&[(display, Options::default())]);
    assert_eq!(code, ExitCode::Success);
    assert!(stdout.is_empty(), "stdout={stdout}");
    assert!(stderr.contains("Good.abc"), "stderr={stderr}");
    assert!(stderr.contains("bytes written"), "stderr={stderr}");
    assert!(temp.path.join("src/Good.abc").exists());
}

#[test]
fn kit_run_missing_file_is_success_with_stderr_line() {
    let temp = TempDir::new("missing");
    let display = temp
        .path
        .join("src/Missing.as")
        .to_string_lossy()
        .into_owned();
    let (code, stdout, stderr) = run_jobs(&[(display.clone(), Options::default())]);
    assert_eq!(code, ExitCode::Success);
    assert!(stdout.is_empty());
    assert_eq!(stderr, format!("Unable to open file: {display}\n"));
}

#[test]
fn kit_run_directory_is_failure() {
    let temp = TempDir::new("dir");
    let display = temp.path.join("src").to_string_lossy().into_owned();
    let (code, _, stderr) = run_jobs(&[(display, Options::default())]);
    assert_eq!(code, ExitCode::Failure);
    assert!(stderr.starts_with("Exception in thread \"main\" java.io.FileNotFoundException: "));
    assert!(stderr.contains("Is a directory"));
}

#[test]
fn kit_run_stops_at_first_directory_job() {
    let temp = TempDir::new("stop");
    let good = temp.write_src("Good.as", "var x = 1;\n");
    let dir = temp.path.join("src").to_string_lossy().into_owned();
    let (code, _, _) = run_jobs(&[(dir, Options::default()), (good, Options::default())]);
    assert_eq!(code, ExitCode::Failure);
    assert!(!temp.path.join("src/Good.abc").exists());
}

#[test]
fn filespec_ext_cases() {
    assert_eq!(ash_asc::filespec_ext("a.as"), ".as");
    assert_eq!(ash_asc::filespec_ext("a.es"), ".es");
    assert_eq!(ash_asc::filespec_ext("a.js"), ".js");
    assert_eq!(ash_asc::filespec_ext("a.AS"), "");
    assert_eq!(ash_asc::filespec_ext("noext"), "");
    assert_eq!(ash_asc::filespec_ext(""), "");
}
