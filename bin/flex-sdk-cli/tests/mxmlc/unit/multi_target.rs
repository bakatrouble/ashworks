//! Multi-target invocation tests (`--target=<source>[=<output>]`):
//! byte-compare against separate `cli::run` invocations, attempt-all
//! failure aggregation, library-target rejection, and CLI validation —
//! driven through the public [`flex_sdk_cli::mxmlc::cli::run`] entry point with
//! hermetic fixture configs (no SDK), mirroring `link_swc` staging.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::io::Write as _;
use std::process::ExitCode;

use flex_sdk_cli::mxmlc::cli::multi_target::{TargetKind, TargetSpec};
use flex_sdk_cli::mxmlc::cli::run;

pub(super) fn scratch(name: &str) -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-multi-{name}-{n}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("frameworks")).expect("create scratch dir");
    dir
}

fn fixture_config() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

/// Base argv: hermetic frameworks dir + minimal config (same shape as
/// the `link_swc` compile helper). All paths absolute: the harness
/// runs cases in parallel threads, cwd is never touched.
pub(super) fn base_args(dir: &std::path::Path) -> Vec<String> {
    vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture_config().to_string_lossy().into_owned(),
    ]
}

pub(super) fn run_raw(args: &[String]) -> (ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = run(args, &mut out, &mut err);
    (code, out, err)
}

/// `ExitCode` has no stable numeric accessor: probe the 256 values.
pub(super) fn exit_n(code: ExitCode) -> u32 {
    (0..=255u16)
        .find(|&n| code == ExitCode::from(u8::try_from(n).unwrap_or(u8::MAX)))
        .map_or(999, u32::from)
}

/// Tag debug dump with volatile fields masked (ProductInfo
/// compilation_date millis, DebugId bytes) — the same oracle
/// `tests/e2e_pipeline.rs::masked_tag_dump` uses. Raw SWF bytes are
/// never run-to-run stable (the ProductInfo timestamp alone differs
/// between any two compiles, separate invocations included), so
/// multi-vs-separate equivalence is judged on this masked dump.
pub(super) fn masked_tag_dump(swf_bytes: &[u8]) -> Vec<String> {
    let movie = swf::decompress_swf(swf_bytes).expect("decompress output.swf");
    let movie = swf::parse_swf(&movie).expect("parse output.swf (Ruffle reader)");
    movie
        .tags
        .iter()
        .map(|tag| {
            let mut debug = format!("{tag:?}");
            if let Some(pos) = debug.find("compilation_date:") {
                let after = &debug[pos + "compilation_date:".len()..];
                let skipped = after.len() - after.trim_start().len();
                let value_start = pos + "compilation_date:".len() + skipped;
                let value_len = debug[value_start..]
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .map(char::len_utf8)
                    .sum::<usize>();
                debug.replace_range(value_start..value_start + value_len, "0");
            }
            if debug.starts_with("DebugId") {
                debug = "DebugId".to_string();
            }
            debug
        })
        .collect()
}

pub(super) fn write_as(dir: &std::path::Path, rel: &str, class: &str) -> std::path::PathBuf {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("mkdir");
    }
    let mut f = std::fs::File::create(&path).expect("create source");
    writeln!(
        f,
        "package {{ public class {class} {{ public function {class}() {{}} }} }}"
    )
    .expect("write source");
    path
}

#[test]
fn target_spec_parse_forms() {
    let plain = TargetSpec::parse("Main.mxml").expect("plain");
    assert_eq!(plain.source, "Main.mxml");
    assert_eq!(plain.output, None);
    assert_eq!(plain.kind, TargetKind::Application);
    assert_eq!(plain.resolved_output(), "Main.swf");

    let with_output = TargetSpec::parse("src/Main.mxml=out/app.swf").expect("with output");
    assert_eq!(with_output.output.as_deref(), Some("out/app.swf"));
    assert_eq!(with_output.resolved_output(), "out/app.swf");

    let library = TargetSpec::parse("library:Lib.as=Lib.swc").expect("library");
    assert_eq!(library.kind, TargetKind::Library);
    assert_eq!(library.source, "Lib.as");

    let app = TargetSpec::parse("app:Main.as").expect("app prefix");
    assert_eq!(app.kind, TargetKind::Application);

    for bad in ["", "=", "=out.swf", "Main.mxml=", "library:", "app:"] {
        assert!(
            TargetSpec::parse(bad).is_err(),
            "expected malformed: {bad:?}"
        );
    }
}

#[test]
fn multi_success_bytes_match_separate_runs() {
    let dir = scratch("success");
    let a = write_as(&dir, "Alpha.as", "Alpha");
    let b = write_as(&dir, "Beta.as", "Beta");
    let c = write_as(&dir, "sub/Gamma.as", "Gamma");
    let out_a = dir.join("Alpha.swf");
    let out_b = dir.join("Beta.swf");
    let out_c = dir.join("sub/Gamma.swf");

    // Separate invocations first (record bytes per target); the third
    // uses derived output (no -o), like the multi run below.
    for (src, out) in [(&a, &out_a), (&b, &out_b)] {
        let mut args = base_args(&dir);
        args.push("-o".to_string());
        args.push(out.to_string_lossy().into_owned());
        args.push(src.to_string_lossy().into_owned());
        let (code, _, err) = run_raw(&args);
        assert_eq!(exit_n(code), 0, "separate compile failed: {err}");
    }
    {
        let mut args = base_args(&dir);
        args.push(c.to_string_lossy().into_owned());
        let (code, _, err) = run_raw(&args);
        assert_eq!(exit_n(code), 0, "separate derived compile failed: {err}");
    }
    let separate: Vec<Vec<u8>> = [&out_a, &out_b, &out_c]
        .iter()
        .map(|p| std::fs::read(p).expect("separate output missing"))
        .collect();
    for p in [&out_a, &out_b, &out_c] {
        std::fs::remove_file(p).expect("remove separate output");
    }

    // One multi-target invocation: two explicit outputs, one derived.
    let mut args = base_args(&dir);
    args.push(format!("--target={}={}", a.display(), out_a.display()));
    args.push(format!("--target={}={}", b.display(), out_b.display()));
    args.push(format!("--target={}", c.display()));
    let (code, out, err) = run_raw(&args);
    assert_eq!(exit_n(code), 0, "multi compile failed: {err}");
    // The shared config loads (and prints `Loading`) exactly once.
    assert_eq!(
        out.matches("Loading configuration file").count(),
        1,
        "stdout was: {out}"
    );
    for (expected, path) in separate.iter().zip([&out_a, &out_b, &out_c]) {
        let produced = std::fs::read(path).expect("multi output missing");
        assert_eq!(
            masked_tag_dump(&produced),
            masked_tag_dump(expected),
            "multi output differs from separate run for {path:?}"
        );
    }
}

#[test]
fn multi_attempts_all_targets_and_aggregates_exit() {
    let dir = scratch("aggregate");
    let good = write_as(&dir, "Good.as", "Good");
    let missing1 = dir.join("Missing1.as");
    let missing2 = dir.join("Missing2.as");
    let good_out = dir.join("Good.swf");

    let mut args = base_args(&dir);
    args.push(format!(
        "--target={}={}",
        missing1.display(),
        dir.join("m1.swf").display()
    ));
    args.push(format!(
        "--target={}={}",
        good.display(),
        good_out.display()
    ));
    args.push(format!(
        "--target={}={}",
        missing2.display(),
        dir.join("m2.swf").display()
    ));
    let (code, _, err) = run_raw(&args);
    // Two unreadable targets: one `Error:` line each, exit == total.
    assert_eq!(exit_n(code), 2, "stderr was: {err}");
    assert!(good_out.is_file(), "good target must still compile");
    let first = err.find("Missing1.as").expect("first missing on stderr");
    let second = err.find("Missing2.as").expect("second missing on stderr");
    assert!(first < second, "argv order preserved: {err}");
    assert!(!dir.join("m1.swf").exists());
    assert!(!dir.join("m2.swf").exists());
}

#[test]
fn multi_library_target_fails_per_target() {
    let dir = scratch("library");
    let lib = write_as(&dir, "Lib.as", "Lib");
    let app = write_as(&dir, "App.as", "App");
    let lib_out = dir.join("Lib.swc");
    let app_out = dir.join("App.swf");

    let mut args = base_args(&dir);
    args.push(format!(
        "--target=library:{}={}",
        lib.display(),
        lib_out.display()
    ));
    args.push(format!("--target={}={}", app.display(), app_out.display()));
    let (code, _, err) = run_raw(&args);
    assert_eq!(exit_n(code), 1, "stderr was: {err}");
    assert!(
        err.contains("library targets are not supported in multi-target mode"),
        "stderr was: {err}"
    );
    assert!(app_out.is_file(), "application target must still compile");
    assert!(!lib_out.exists(), "library target writes no output");
}

#[test]
fn multi_rejects_duplicate_outputs_before_compiling() {
    let dir = scratch("dupout");
    let a = write_as(&dir, "A.as", "A");
    let b = write_as(&dir, "B.as", "B");
    let shared = dir.join("same.swf");

    let mut args = base_args(&dir);
    args.push(format!("--target={}={}", a.display(), shared.display()));
    args.push(format!("--target={}={}", b.display(), shared.display()));
    let (code, out, err) = run_raw(&args);
    assert_eq!(exit_n(code), 1, "stderr was: {err}");
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "stdout: {out}"
    );
    assert!(
        err.contains("duplicate --target output"),
        "stderr was: {err}"
    );
    assert!(
        !shared.exists(),
        "nothing compiles on a rejected invocation"
    );
}

#[test]
fn multi_validation_rejects_mixed_and_conflicting_forms() {
    let dir = scratch("validate");
    let a = write_as(&dir, "A.as", "A");
    let b = write_as(&dir, "B.as", "B");
    let a_str = a.to_string_lossy().into_owned();
    let b_str = b.to_string_lossy().into_owned();

    // Positional file-spec plus --target.
    let mut args = base_args(&dir);
    args.push(format!("--target={a_str}"));
    args.push(b_str.clone());
    let (code, _, err) = run_raw(&args);
    assert_eq!(exit_n(code), 1, "stderr was: {err}");
    assert!(
        err.contains("--target may not be combined with file-spec arguments"),
        "stderr was: {err}"
    );

    // Shared -o with two targets.
    let mut args = base_args(&dir);
    args.push("-o".to_string());
    args.push(dir.join("x.swf").to_string_lossy().into_owned());
    args.push(format!("--target={a_str}"));
    args.push(format!("--target={b_str}"));
    let (code, _, err) = run_raw(&args);
    assert_eq!(exit_n(code), 1, "stderr was: {err}");
    assert!(
        err.contains("--output may not be combined with --target"),
        "stderr was: {err}"
    );

    // Malformed --target value.
    let mut args = base_args(&dir);
    args.push("--target=".to_string());
    let (code, _, err) = run_raw(&args);
    assert_eq!(exit_n(code), 1, "stderr was: {err}");
    assert!(err.contains("invalid --target ''"), "stderr was: {err}");

    // -link-report shared across multiple targets.
    let mut args = base_args(&dir);
    args.push("-link-report".to_string());
    args.push(dir.join("report.xml").to_string_lossy().into_owned());
    args.push(format!("--target={a_str}"));
    args.push(format!("--target={b_str}"));
    let (code, _, err) = run_raw(&args);
    assert_eq!(exit_n(code), 1, "stderr was: {err}");
    assert!(
        err.contains("-link-report may not be used with multiple --target targets"),
        "stderr was: {err}"
    );
}

#[test]
fn multi_targets_in_different_directories() {
    // Same class name in two source dirs: per-target source-path
    // seeding (target parent first) keeps them independent, and
    // absolute paths need no cwd assumptions.
    let dir = scratch("dirs");
    let one = write_as(&dir, "one/App.as", "App");
    let two = write_as(&dir, "two/App.as", "App");
    let out_one = dir.join("out1/App.swf");
    let out_two = dir.join("out2/App.swf");
    std::fs::create_dir_all(dir.join("out1")).expect("mkdir out1");
    std::fs::create_dir_all(dir.join("out2")).expect("mkdir out2");

    let mut args = base_args(&dir);
    args.push(format!("--target={}={}", one.display(), out_one.display()));
    args.push(format!("--target={}={}", two.display(), out_two.display()));
    let (code, _, err) = run_raw(&args);
    assert_eq!(exit_n(code), 0, "stderr was: {err}");
    assert!(out_one.is_file() && out_two.is_file());
}

#[test]
fn single_target_flag_matches_positional_output() {
    let dir = scratch("single");
    let src = write_as(&dir, "Solo.as", "Solo");
    let out = dir.join("Solo.swf");

    let mut args = base_args(&dir);
    args.push("-o".to_string());
    args.push(out.to_string_lossy().into_owned());
    args.push(src.to_string_lossy().into_owned());
    let (pos_code, _, pos_err) = run_raw(&args);
    assert_eq!(exit_n(pos_code), 0, "positional failed: {pos_err}");
    let positional = std::fs::read(&out).expect("positional output");
    std::fs::remove_file(&out).expect("remove positional output");

    let mut args = base_args(&dir);
    args.push(format!("--target={}={}", src.display(), out.display()));
    let (code, _, err) = run_raw(&args);
    assert_eq!(exit_n(code), 0, "single --target failed: {err}");
    let flagged = std::fs::read(&out).expect("--target output");
    assert_eq!(masked_tag_dump(&flagged), masked_tag_dump(&positional));
}

#[test]
fn multi_sibling_config_is_not_layered() {
    // General multi rule: one shared config per invocation, so the
    // automatic `<stem>-config.xml` sibling layer (single-target
    // mode) never applies to any target. A sibling next to the first
    // target must not leak into the shared config: if it did, the
    // sibling's bogus <output> would claim the build (or error), and
    // this compile would not exit 0 with per-target outputs.
    let dir = scratch("sibling");
    let a = write_as(&dir, "A.as", "A");
    let b = write_as(&dir, "B.as", "B");
    std::fs::write(
        dir.join("A-config.xml"),
        "<flex-config><target-player>99.0</target-player></flex-config>\n",
    )
    .expect("write sibling config");
    let out_a = dir.join("A.swf");
    let out_b = dir.join("B.swf");

    let mut args = base_args(&dir);
    args.push(format!("--target={}", a.display()));
    args.push(format!("--target={}", b.display()));
    let (code, _, err) = run_raw(&args);
    assert_eq!(exit_n(code), 0, "stderr was: {err}");
    assert!(out_a.is_file() && out_b.is_file());
}
