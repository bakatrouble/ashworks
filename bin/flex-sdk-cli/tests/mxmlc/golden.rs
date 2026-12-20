//! `mxmlc` golden tests: `--version` / `--help` parity plus
//! config-resolution goldens (defaults < file < CLI, `flexlib` expansion,
//! `--dump-config`). Compilation itself is still unimplemented, so every
//! golden here ends at resolution: exit codes, stderr markers, and the
//! dumped XML bytes.

#![expect(clippy::expect_used, reason = "integration test: fail loudly on bugs")]

use std::path::PathBuf;
use std::process::Command;

fn exe() -> PathBuf {
    golden_harness::corpus::bin_exe("CARGO_BIN_EXE_ashworks-compat")
}

fn fixture() -> PathBuf {
    // FLEX-289: the fixture moved with the mxmlc unit tests to
    // flex-compiler; this binary-level test resolves it from the
    // workspace root.
    golden_harness::corpus::workspace_root()
        .join("crates/flex-compiler/tests/mxmlc/fixtures/minimal-flex-config.xml")
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(exe())
        .arg("mxmlc")
        .args(args)
        .output()
        .expect("run mxmlc")
}

#[test]
fn version_flag_exits_zero_with_build_stamp() {
    let out = run(&["--version"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    // Reference `mxmlc -version` prints exactly `Version 4.16.1 build
    // 20171115` (binary SDK, also pinned by fabricated `h01-version`).
    assert!(stdout.contains("Version 4.16.1"), "stdout was: {stdout}");
}

#[test]
fn help_flag_exits_zero_with_usage() {
    let out = run(&["--help"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    // Reference `--help` prints the banner plus `-help [keyword] [...]`
    // (binary SDK, also pinned by fabricated `h04-help-bare`).
    assert!(stdout.contains("-help [keyword]"), "stdout was: {stdout}");
}

#[test]
fn unknown_flag_exits_two() {
    let out = run(&["--frobnicate", "Main.mxml"]);
    // Reference `mxmlc --frobnicate …` exits 1 (one `Error:` line):
    // `command line: Error: unknown configuration variable
    // 'frobnicate'` (binary SDK, direct probe 2026-12-11).
    assert_eq!(out.status.code(), Some(1));
    assert!(!out.stderr.is_empty(), "expected clap error on stderr");
}

#[test]
fn two_file_specs_exit_two_as_only_one_source() {
    let out = run(&["A.mxml", "B.mxml"]);
    // Reference exits 1: `Error: only one source is allowed in the
    // filespec` (binary SDK, direct probe 2026-12-11).
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("only one source"), "stderr was: {stderr}");
}

#[test]
fn missing_file_spec_exits_two_as_must_specify_target() {
    let out = run(&[]);
    // Reference bare `mxmlc` (config loads) exits 1 with `Error: a target
    // file must be specified` (fabricated `h19-no-args` fingerprint).
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("target file must be specified"),
        "stderr was: {stderr}"
    );
}

#[test]
fn missing_explicit_load_config_exits_two() {
    let out = run(&[
        "--load-config",
        "/nonexistent-spike-config.xml",
        "Main.mxml",
    ]);
    // Reference exits 1: `command line: Error: unable to open
    // '/nonexistent-spike-config.xml'` (binary SDK, direct probe).
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("unable to open"), "stderr was: {stderr}");
}

/// Resolution golden: fixture file beats defaults, `${flexlib}` expands,
/// and the dump round-trips the covered subset with per-value sources.
/// Like the reference (`-dump-config` writes the dump, then the missing
/// target still errors: exit 1 — binary SDK, direct probe 2026-12-11),
/// a missing file-spec after a successful dump exits 1, not 0.
#[test]
fn dump_config_resolves_file_over_defaults() {
    let dir = tempfile_dir();
    let dump = dir.join("dump.xml");
    let out = run(&[
        "--flexlib",
        "/sdk",
        "--load-config",
        &fixture().to_string_lossy(),
        "--dump-config",
        &dump.to_string_lossy(),
        "Main.mxml",
    ]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let dumped = std::fs::read_to_string(&dump).expect("read dump");
    // File layer wins over baked-in defaults (11.1 -> 27.0).
    assert!(
        dumped.contains("<target-player>27.0</target-player>"),
        "{dumped}"
    );
    assert!(
        dumped.contains("<!-- target-player: specifies the version of the player"),
        "{dumped}"
    );
    // Untouched fields keep defaults.
    assert!(
        dumped.contains(
            "<!-- compiler.debug: generates a movie that is suitable for debugging-->\n      <debug>false</debug>"
        ),
        "{dumped}"
    );
    // `${flexlib}` expansion in path lists.
    assert!(
        dumped.contains("<path-element>/sdk/libs/playerglobal.swc</path-element>"),
        "{dumped}"
    );
    // Dump re-parses (covered-subset round trip).
    assert!(dumped.starts_with("<flex-config>\n"));
}

/// CLI flags beat the file layer and are marked `command line`. Exit 1:
/// the dump is written, then the missing file-spec errors (reference
/// `-dump-config` behavior — binary SDK, direct probe 2026-12-11).
#[test]
fn dump_config_cli_overrides_file() {
    let dir = tempfile_dir();
    let dump = dir.join("dump-cli.xml");
    let out = run(&[
        "--flexlib",
        "/sdk",
        "--load-config",
        &fixture().to_string_lossy(),
        "--target-player",
        "11.1",
        // `=` form: bare booleans never consume the next token (reference
        // `u12`: `-compiler.debug Hello.as` leaves both positionals intact,
        // so a space `true` would become a second file-spec).
        "--debug=true",
        "--dump-config",
        &dump.to_string_lossy(),
        "Main.mxml",
    ]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let dumped = std::fs::read_to_string(&dump).expect("read dump");
    assert!(
        dumped.contains("<target-player>11.1</target-player>"),
        "{dumped}"
    );
    assert!(dumped.contains("<debug>true</debug>"), "{dumped}");
}

/// Without `--dump-config`, a file-spec now compiles: a missing target is an
/// input error (exit 1, one `Error:` line — reference `mxmlc Missing.mxml`
/// exits 1 with `Error: unable to open '…'`; binary SDK, direct probe),
/// still after full config resolution.
#[test]
fn file_spec_reports_missing_target_after_resolution() {
    let out = run(&[
        "--flexlib",
        "/sdk",
        "--load-config",
        &fixture().to_string_lossy(),
        "Main.mxml",
    ]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("cannot read"), "stderr was: {stderr}");
    assert!(stderr.contains("Main.mxml"), "stderr was: {stderr}");
}

fn tempfile_dir() -> PathBuf {
    // Unique per test: tests in one process share the pid, so mix in a
    // per-call atomic counter.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-spike-golden-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}
