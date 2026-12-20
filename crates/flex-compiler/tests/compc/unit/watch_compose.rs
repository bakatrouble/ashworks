//! `--watch` composition tests for `compc` (slice 2): the
//! watch-specific rejections (structured diagnostics, `--check`),
//! the flags compc does not define (unknown-variable parse errors,
//! exactly as non-watch), flag spellings, bare-token behavior, and
//! `--watch=false`. Contract: `docs/workflow/incremental.md`.

use std::process::Command;

use flex_compiler::compc::args::CompcArgs;

use super::watch_harness::{
    WAIT, WatchChild, exe, fixture_args, helper_as, progress_lines, scratch, write_helper,
};

#[test]
fn flag_spellings_match_mxmlc() {
    // Same port-only spelling as `mxmlc`: bare double-dash,
    // single-dash Java form, and `=<bool>` forms land on one field.
    for (raw, expected) in [
        (&["--watch"][..], Some(true)),
        (&["-watch"][..], Some(true)),
        (&["--watch=true"][..], Some(true)),
        (&["--watch=false"][..], Some(false)),
        (&["-watch=false"][..], Some(false)),
    ] {
        let owned: Vec<String> = raw.iter().map(|s| (*s).to_string()).collect();
        let parsed = CompcArgs::parse(&owned).expect("parse watch flag");
        assert_eq!(parsed.watch, expected, "raw: {raw:?}");
        assert_eq!(parsed.is_watch_mode(), expected.unwrap_or(false));
    }
    assert_eq!(CompcArgs::default().watch, None);
    assert!(!CompcArgs::default().is_watch_mode());
}

#[test]
fn composition_rejections_exit_before_compiling() {
    let dir = scratch("compose");
    write_helper(&dir, &helper_as("hello-v1"));
    // (extra args, expected needle, needle is stdout not stderr)
    let cases: Vec<(Vec<String>, &str, bool)> = vec![
        (
            vec!["--watch".into(), "--diagnostics-format=json".into()],
            "--watch may not be used with structured diagnostics",
            true,
        ),
        (
            vec!["--watch".into(), "--diagnostics-format=sarif".into()],
            "--watch may not be used with structured diagnostics",
            true,
        ),
        // compc defines --check (port-only, as in `mxmlc`) and
        // rejects the watch combination; --project/-dump-config stay
        // unknown-variable parse errors, identical to non-watch.
        (
            vec!["--watch".into(), "--check".into()],
            "--watch may not be combined with --check",
            false,
        ),
        (
            vec!["--watch".into(), "--project=flex.toml".into()],
            "unknown configuration variable 'project'",
            false,
        ),
        (
            vec!["--watch".into(), "-dump-config=d.xml".into()],
            "unknown configuration variable 'dump-config'",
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
        assert!(!dir.join("lib.swc").exists(), "case {extra:?} compiled");
    }
}

#[test]
fn bare_tokens_are_ignored_as_today_and_watch_runs() {
    // compc has no file-spec argument: bare tokens are ignored by
    // the one-shot driver today, and watch mode keeps that.
    let dir = scratch("bare");
    write_helper(&dir, &helper_as("hello-v1"));
    let mut args = fixture_args(&dir, &["--watch".to_string()]);
    args.push("Hello.as".to_string());
    let mut child = WatchChild::spawn(&dir, &args);
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "watch entered despite bare token: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(child.alive());
    child.signal("-INT");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(status.code(), Some(0));
}

#[test]
fn watch_false_is_a_normal_compile() {
    let dir = scratch("false");
    write_helper(&dir, &helper_as("hello-v1"));
    let out = Command::new(exe())
        .arg("compc")
        .current_dir(&dir)
        .args(fixture_args(&dir, &["--watch=false".to_string()]))
        .output()
        .expect("run --watch=false compc binary");
    assert_eq!(out.status.code(), Some(0), "terminates like non-watch");
    assert!(dir.join("lib.swc").exists(), "SWC written");
}
