//! `--watch` composition tests (slice 1): every rejected pairing
//! exits 1 before compiling, discovered project mode is rejected,
//! and `--watch=false` is a normal compile. Contract:
//! `docs/workflow/incremental.md`, "Watch mode".

use std::process::Command;

use super::watch_harness::{
    WAIT, WatchChild, exe, fixture_args, fixture_config, scratch, write_fixture,
};

#[test]
fn composition_rejections_exit_before_compiling() {
    let dir = scratch("compose");
    write_fixture(&dir, "hello-v1");
    std::fs::write(dir.join("flex.toml"), "[project]\n").unwrap();
    let main = dir
        .join("src")
        .join("Main.as")
        .to_string_lossy()
        .into_owned();
    let cases: Vec<(Vec<String>, &str, bool)> = vec![
        // (extra args, expected needle, needle is stdout not stderr)
        (
            vec!["--watch".into(), "--check".into()],
            "--watch may not be combined with --check",
            false,
        ),
        (
            vec![
                "--watch".into(),
                format!("-dump-config={}", dir.join("dump.xml").display()),
            ],
            "--watch may not be combined with -dump-config",
            false,
        ),
        (
            vec!["--watch".into(), format!("--target={main}")],
            "--watch may not be combined with --target",
            false,
        ),
        (
            vec!["--watch".into(), main.clone()],
            "--watch requires exactly one file-spec",
            false,
        ),
        (
            vec![
                "--watch".into(),
                "--project".into(),
                dir.join("flex.toml").to_string_lossy().into_owned(),
            ],
            "--watch may not be combined with --project",
            false,
        ),
        (
            vec!["--watch".into(), "--diagnostics-format=json".into()],
            "--watch may not be used with structured diagnostics",
            true,
        ),
        (
            vec!["--watch".into(), "--bogus-var-xyz".into()],
            "unknown configuration variable",
            false,
        ),
    ];
    for (extra, needle, in_stdout) in cases {
        let child = WatchChild::spawn(&dir, &fixture_args(&dir, &extra));
        let (status, out, err) = child.finish(WAIT);
        assert_eq!(status.code(), Some(1), "case {extra:?}: {out} / {err}");
        let haystack = if in_stdout { &out } else { &err };
        assert!(
            haystack.contains(needle),
            "case {extra:?} missing {needle}: stdout={out} stderr={err}"
        );
        assert!(!dir.join("out.swf").exists(), "case {extra:?} compiled");
        assert!(!dir.join("dump.xml").exists(), "case {extra:?} dumped");
    }
}

#[test]
fn discovered_project_mode_is_rejected() {
    let dir = scratch("discover");
    write_fixture(&dir, "hello-v1");
    std::fs::write(dir.join("flex.toml"), "[project]\n").unwrap();
    let args = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture_config().to_string_lossy().into_owned(),
        "--watch".to_string(),
    ];
    let child = WatchChild::spawn(&dir, &args);
    let (status, out, err) = child.finish(WAIT);
    assert_eq!(status.code(), Some(1), "stdout={out} stderr={err}");
    assert!(
        err.contains("--watch may not be combined with --project"),
        "stderr={err}"
    );
}

#[test]
fn watch_false_is_a_normal_compile() {
    let dir = scratch("false");
    write_fixture(&dir, "hello-v1");
    let out = Command::new(exe())
        .current_dir(&dir)
        .args(fixture_args(&dir, &["--watch=false".to_string()]))
        .output()
        .expect("run --watch=false binary");
    assert_eq!(out.status.code(), Some(0), "terminates like non-watch");
    assert!(dir.join("out.swf").exists(), "SWF written");
}
