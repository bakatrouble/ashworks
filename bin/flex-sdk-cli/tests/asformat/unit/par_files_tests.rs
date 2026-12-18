//! FLEX-236 at `--threads 4`: parallel per-file
//! capture+replay pinned absolutely — stdout, stderr, exit
//! code, and `--write-files` final bytes — including with a
//! failing file in the mix. Duplicate path arguments take
//! the serial fallback, so `--write-files` re-reads the
//! rewritten content for the second occurrence.
//! (threads=1-vs-4 equality asserts cut by FLEX-261.)

use flex_sdk_cli::asformat::cli::run_with_stdin as run_format_cli;
use flex_sdk_cli::asformat::lint_cli::run_with_stdin as run_lint_cli;
use flex_sdk_cli::asformat::par_files::{has_duplicate_paths, indexed_parallel, resolve_threads};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

type RunFn = fn(
    &[String],
    &mut dyn std::io::Read,
    &mut dyn std::io::Write,
    &mut dyn std::io::Write,
) -> ExitCode;

fn run_with(run: RunFn, args: &[String], stdin: &str) -> (ExitCode, String, String) {
    let mut input = Cursor::new(stdin.as_bytes().to_vec());
    let mut out: Vec<u8> = Vec::new();
    let mut err: Vec<u8> = Vec::new();
    let code = run(args, &mut input, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| (*s).to_string()).collect()
}

fn run_format(args: &[&str]) -> (ExitCode, String, String) {
    run_with(run_format_cli, &strings(args), "")
}

fn run_lint(args: &[&str]) -> (ExitCode, String, String) {
    run_with(run_lint_cli, &strings(args), "")
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("asformat-par-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
}

/// Replace a fixture dir's path so two otherwise-identical
/// fixtures (serial run vs parallel run) compare equal.
fn normalized(text: &str, dir: &Path) -> String {
    text.replace(&dir.display().to_string(), "<DIR>")
}

#[test]
fn format_parallel_check_with_failing_file() {
    let dir = scratch("fmtcheck");
    let bad = dir.join("Bad.as");
    let dirty = dir.join("A.as");
    let clean = dir.join("C.as");
    write(&bad, "package {\n");
    write(&dirty, "var a=1;\n");
    write(&clean, "var c = 3;\n");
    let (b, a, c) = (
        bad.to_str().unwrap(),
        dirty.to_str().unwrap(),
        clean.to_str().unwrap(),
    );
    let outcome = run_format(&["--threads", "4", "--check", "--list-files", b, a, c]);
    let (code, out, err) = &outcome;
    assert_eq!(*code, ExitCode::from(1));
    assert_eq!(out, &format!("{a}\n"));
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.contains("Bad.as"), "{err}");
    // --check wrote nothing.
    assert_eq!(std::fs::read_to_string(&dirty).unwrap(), "var a=1;\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Fresh fixture for one `--write-files` run; returns
/// (dir, dirty_a, bad_b, dirty_c).
fn write_fixture(tag: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let dir = scratch(tag);
    let a = dir.join("A.as");
    let b = dir.join("Bad.as");
    let c = dir.join("C.as");
    write(&a, "var a=1;\n");
    write(&b, "package {\n");
    write(&c, "var c=3;\n");
    (dir, a, b, c)
}

#[test]
fn format_parallel_write_files_bytes_and_output() {
    let (dir_p, a_p, b_p, c_p) = write_fixture("wrparallel");
    let args = |threads: &str, a: &Path, b: &Path, c: &Path| {
        vec![
            "--threads".to_string(),
            threads.to_string(),
            "--write-files".to_string(),
            "--list-files".to_string(),
            c.to_str().unwrap().to_string(),
            b.to_str().unwrap().to_string(),
            a.to_str().unwrap().to_string(),
        ]
    };
    let parallel = run_with(run_format_cli, &args("4", &a_p, &b_p, &c_p), "");
    assert_eq!(parallel.0, ExitCode::from(1));
    // argv order in --list-files output: C before A.
    assert_eq!(normalized(&parallel.1, &dir_p), "<DIR>/C.as\n<DIR>/A.as\n");
    assert_eq!(std::fs::read_to_string(&a_p).unwrap(), "var a = 1;\n");
    assert_eq!(std::fs::read_to_string(&c_p).unwrap(), "var c = 3;\n");
    assert_eq!(std::fs::read_to_string(&b_p).unwrap(), "package {\n");
    let _ = std::fs::remove_dir_all(&dir_p);
}

/// Duplicate arguments decline the parallel path: the
/// second occurrence re-reads the rewritten (now clean)
/// file, so `--list-files` names it exactly once. A
/// parallel capture would list it twice. Variants: the
/// same path twice, a `./` alias of it, and a directory
/// walk overlapping an explicit file.
#[test]
fn format_duplicate_paths_reread_once() {
    for (tag, mode) in [("duppath", 0u8), ("dupalias", 1u8), ("dupoverlap", 2u8)] {
        let dir = scratch(tag);
        let file = dir.join("A.as");
        let a = file.to_str().unwrap();
        let run_once = |threads: &str| {
            write(&file, "var a=1;\n");
            let alias = format!("{}/./A.as", dir.display());
            let d = dir.to_str().unwrap();
            match mode {
                0 => run_format(&["--threads", threads, "--write-files", "--list-files", a, a]),
                1 => run_format(&[
                    "--threads",
                    threads,
                    "--write-files",
                    "--list-files",
                    a,
                    &alias,
                ]),
                _ => run_format(&["--threads", threads, "--write-files", "--list-files", d, a]),
            }
        };
        let outcome = run_once("4");
        assert_eq!(outcome.0, ExitCode::from(0), "mode {mode}: {}", outcome.2);
        assert_eq!(outcome.1, format!("{a}\n"), "mode {mode}");
        assert_eq!(outcome.2, "", "mode {mode}");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "var a = 1;\n",
            "mode {mode}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn lint_parallel_with_failing_file_and_order() {
    let dir = scratch("lintpar");
    let with = dir.join("With.as");
    let bad = dir.join("Bad.as");
    let zero = dir.join("Zero.as");
    let clean = dir.join("Clean.as");
    write(&with, "with (o) {}\n");
    write(&bad, "package {\n");
    write(&zero, "var z = 0123;\n");
    write(&clean, "var c = 3;\n");
    let (w, b, z, c) = (
        with.to_str().unwrap(),
        bad.to_str().unwrap(),
        zero.to_str().unwrap(),
        clean.to_str().unwrap(),
    );
    let outcome = run_lint(&["--threads", "4", w, b, z, c]);
    let (code, out, err) = &outcome;
    assert_eq!(*code, ExitCode::from(2), "{out}");
    assert_eq!(err, "");
    let pos = |needle: &str| out.find(needle).unwrap_or(usize::MAX);
    assert!(
        pos("With.as") < pos("Bad.as") && pos("Bad.as") < pos("Zero.as"),
        "{out}"
    );
    assert!(out.contains(": no-with: "), "{out}");
    assert!(out.contains(": parse-error: "), "{out}");
    assert!(out.contains(": no-leading-zero: "), "{out}");
    assert!(!out.contains("Clean.as"), "{out}");
    // Read-only inputs unchanged.
    assert_eq!(std::fs::read_to_string(&zero).unwrap(), "var z = 0123;\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lint_duplicate_and_single_file_under_threads() {
    let dir = scratch("lintdup");
    let zero = dir.join("Zero.as");
    write(&zero, "var z = 0123;\n");
    let z = zero.to_str().unwrap();
    let outcome_dup = run_lint(&["--threads", "4", z, z]);
    assert_eq!(outcome_dup.0, ExitCode::from(1));
    assert_eq!(outcome_dup.1.lines().count(), 2, "{}", outcome_dup.1);
    let outcome_one = run_lint(&["--threads", "4", z]);
    assert_eq!(outcome_one.1.lines().count(), 1, "{}", outcome_one.1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stdin_modes_accept_threads() {
    // Stdin is single-file mode (never parallelized); the
    // flag must still parse and behave.
    let outcome = run_with(
        run_format_cli,
        &strings(&["--threads", "4", "-"]),
        "var a=1;\n",
    );
    assert_eq!(outcome.0, ExitCode::from(0), "{}", outcome.2);
    assert_eq!(outcome.1, "var a = 1;\n");
    let outcome = run_with(
        run_lint_cli,
        &strings(&["--threads", "4", "-"]),
        "var a = 0123;\n",
    );
    assert_eq!(outcome.0, ExitCode::from(1));
}

/// Direct guards on the parallel seam itself (the CLI
/// equivalence tests above cannot distinguish "parallel
/// ran correctly" from "silently fell back to serial").
/// FLEX-253: sequential-shaped cases (threads=1, single
/// file) capture on one spawned worker and return `Some`;
/// duplicate paths alone decline (`None`) so the caller
/// runs the interleaved loop (see `par_files`).
#[test]
fn indexed_parallel_runs_sequential_cases_and_declines_duplicates() {
    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }
    let work = |path: &Path| path.display().to_string();
    assert_eq!(
        indexed_parallel(&paths(&["a.as", "b.as"]), 1, work).expect("threads=1 captures serially"),
        ["a.as", "b.as"]
    );
    assert_eq!(
        indexed_parallel(&paths(&["a.as"]), 4, work).expect("single file captures serially"),
        ["a.as"]
    );
    assert!(indexed_parallel(&paths(&["a.as", "a.as"]), 4, work).is_none());
    let files = paths(&["c.as", "a.as", "b.as"]);
    let results = indexed_parallel(&files, 4, work).expect("distinct files run parallel");
    assert_eq!(results, ["c.as", "a.as", "b.as"]);
}

#[test]
fn threads_resolution_and_canonical_duplicate_detection() {
    assert_eq!(resolve_threads(Some(1)), 1);
    assert_eq!(resolve_threads(Some(7)), 7);
    assert!(resolve_threads(Some(0)) >= 1);
    assert!(resolve_threads(None) >= 1);
    let dir = scratch("alias");
    let file = dir.join("A.as");
    write(&file, "var a = 1;\n");
    assert!(has_duplicate_paths(&[file.clone(), dir.join("./A.as")]));
    assert!(!has_duplicate_paths(&[file, dir.join("B.as")]));
    let _ = std::fs::remove_dir_all(&dir);
}
