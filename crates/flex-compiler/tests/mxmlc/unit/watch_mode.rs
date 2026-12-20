//! `--watch` lifecycle tests (slice 1): initial-compile parity,
//! rebuild on source-path edits, idle stability, broken-edit
//! recovery, and interrupt exit codes. Contract:
//! `docs/workflow/incremental.md`, "Watch mode".

use std::process::Command;
use std::time::Duration;

use super::watch_harness::{
    BROKEN_HELPER, WAIT, WatchChild, cache_entries, clean_dump, exe, fixture_args, helper_as,
    normalize_progress, progress_lines, scratch, swf_dump, write_fixture, write_helper,
};

#[test]
fn initial_compile_matches_non_watch_and_sigint_exits_zero() {
    let dir = scratch("initial");
    write_fixture(&dir, "hello-v1");

    let plain = Command::new(exe())
        .arg("mxmlc")
        .current_dir(&dir)
        .args(fixture_args(&dir, &[]))
        .output()
        .expect("run non-watch binary");
    assert_eq!(plain.status.code(), Some(0), "non-watch stderr");
    let plain_out = String::from_utf8_lossy(&plain.stdout).into_owned();
    let plain_err = String::from_utf8_lossy(&plain.stderr).into_owned();
    let plain_dump = swf_dump(&dir);
    std::fs::remove_file(dir.join("out.swf")).ok();

    let mut child = WatchChild::spawn(&dir, &fixture_args(&dir, &["-watch".to_string()]));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial compile output: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(child.alive(), "watch process stays alive after compile");
    assert_eq!(swf_dump(&dir), plain_dump, "initial SWF == non-watch SWF");

    child.signal("-INT");
    let (status, out, err) = child.finish(WAIT);
    assert_eq!(
        status.code(),
        Some(0),
        "SIGINT after a good compile exits 0 (last-compile code)"
    );
    assert_eq!(
        normalize_progress(&out),
        normalize_progress(&plain_out),
        "initial stdout == non-watch stdout"
    );
    assert_eq!(err, plain_err, "initial stderr == non-watch stderr");
}

#[test]
fn rebuild_on_source_path_edit_and_idle_is_stable() {
    let dir = scratch("rebuild");
    let cache = dir.join("cache");
    write_fixture(&dir, "hello-v1");
    let extra = vec![
        "--watch".to_string(),
        format!("--incremental-cache-dir={}", cache.display()),
    ];
    let mut child = WatchChild::spawn(&dir, &fixture_args(&dir, &extra));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(cache_entries(&cache) >= 1, "cache dir honored");
    let v1_dump = swf_dump(&dir);

    // (c) No change -> no rebuild: output and SWF stay put.
    let settled_out = child.stdout.clone();
    let settled_meta = std::fs::metadata(dir.join("out.swf"))
        .expect("out.swf")
        .modified()
        .expect("mtime");
    std::thread::sleep(Duration::from_millis(1200));
    child.drain();
    assert!(child.alive());
    assert_eq!(child.stdout, settled_out, "no rebuild while idle");
    assert_eq!(
        std::fs::metadata(dir.join("out.swf"))
            .expect("out.swf")
            .modified()
            .expect("mtime"),
        settled_meta,
        "SWF untouched while idle"
    );

    // (b) Edit a source-path sibling -> rebuild reflects the edit.
    write_helper(&dir, &helper_as("hello-v2"));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "rebuild output: {} / {}",
        child.stdout,
        child.stderr
    );
    let v2_dump = swf_dump(&dir);
    assert_ne!(v2_dump, v1_dump, "rebuild changed the SWF");
    assert_eq!(v2_dump, clean_dump(&dir), "rebuild == clean compile");
    assert!(cache_entries(&cache) >= 1, "cache still honored");

    child.signal("-TERM");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(
        status.code(),
        Some(0),
        "SIGTERM exits with last-compile code"
    );
}

#[test]
fn broken_edit_keeps_watching_fix_rebuilds_interrupt_reports_last() {
    let dir = scratch("broken");
    write_fixture(&dir, "hello-v1");
    let mut child = WatchChild::spawn(&dir, &fixture_args(&dir, &["--watch".to_string()]));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );

    // (d) Broken edit: diagnostics print, process stays alive.
    write_helper(&dir, BROKEN_HELPER);
    assert!(
        child.wait_until(WAIT, |_, err| err.matches("Error:").count() >= 1),
        "broken-edit diagnostics: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(child.alive(), "still watching after a failed compile");
    assert_eq!(progress_lines(&child.stdout), 1, "no SWF progress on error");

    // Fix edit: successful rebuild.
    write_helper(&dir, &helper_as("hello-v3"));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "fix rebuild output: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(child.alive());
    assert_eq!(swf_dump(&dir), clean_dump(&dir), "fix rebuild == clean");

    // Break again, then interrupt: exit code is the last compile's.
    write_helper(&dir, BROKEN_HELPER);
    assert!(
        child.wait_until(WAIT, |_, err| err.matches("Error:").count() >= 2),
        "second broken diagnostics: {} / {}",
        child.stdout,
        child.stderr
    );
    child.signal("-INT");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(
        status.code(),
        Some(1),
        "SIGINT after a failed compile exits with that compile's code"
    );
}
