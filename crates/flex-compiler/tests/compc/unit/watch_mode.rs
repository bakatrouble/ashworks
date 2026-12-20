//! `--watch` lifecycle tests for `compc` (slice 2): initial
//! parity with a non-watch run, rebuild on source edits, idle
//! stability, broken-edit recovery, interrupt exit codes, and
//! `-directory` mode. Contract: `docs/workflow/incremental.md`,
//! "Watch mode".

use std::process::Command;
use std::time::{Duration, Instant};

use super::watch_harness::{
    BROKEN_HELPER, WAIT, WatchChild, archive_payloads, cache_entries, clean_payloads, dir_payloads,
    exe, fixture_args, helper_as, normalize_progress, progress_lines, scratch,
    wait_archive_payloads, write_helper,
};

fn payload_has(payloads: &[(String, Vec<u8>)], needle: &[u8]) -> bool {
    payloads
        .iter()
        .any(|(_, abc)| abc.windows(needle.len()).any(|w| w == needle))
}

#[test]
fn initial_matches_non_watch_and_sigint_exits_zero() {
    let dir = scratch("initial");
    write_helper(&dir, &helper_as("hello-v1"));

    let plain = Command::new(exe())
        .arg("compc")
        .current_dir(&dir)
        .args(fixture_args(&dir, &[]))
        .output()
        .expect("run non-watch compc binary");
    assert_eq!(plain.status.code(), Some(0), "non-watch stderr");
    let plain_out = String::from_utf8_lossy(&plain.stdout).into_owned();
    let plain_err = String::from_utf8_lossy(&plain.stderr).into_owned();
    let plain_payloads = archive_payloads(&dir);
    assert!(
        payload_has(&plain_payloads, b"hello-v1"),
        "non-watch ABC carries the body"
    );
    std::fs::remove_file(dir.join("lib.swc")).ok();

    let mut child = WatchChild::spawn(&dir, &fixture_args(&dir, &["-watch".to_string()]));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(child.alive(), "watch process stays alive after compile");
    assert_eq!(
        archive_payloads(&dir),
        plain_payloads,
        "initial ABC payloads == non-watch"
    );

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
fn rebuild_on_source_edit_and_idle_is_stable() {
    let dir = scratch("rebuild");
    let cache = dir.join("cache");
    write_helper(&dir, &helper_as("hello-v1"));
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
    let v1_payloads = archive_payloads(&dir);

    // Idle: no rebuild, SWC untouched.
    let settled_out = child.stdout.clone();
    let settled_meta = std::fs::metadata(dir.join("lib.swc"))
        .expect("lib.swc")
        .modified()
        .expect("mtime");
    std::thread::sleep(Duration::from_millis(1200));
    child.drain();
    assert!(child.alive());
    assert_eq!(child.stdout, settled_out, "no rebuild while idle");
    assert_eq!(
        std::fs::metadata(dir.join("lib.swc"))
            .expect("lib.swc")
            .modified()
            .expect("mtime"),
        settled_meta,
        "SWC untouched while idle"
    );

    // Source edit: rebuild payloads carry the new body and match a
    // clean compile exactly.
    write_helper(&dir, &helper_as("hello-v2"));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "rebuild output: {} / {}",
        child.stdout,
        child.stderr
    );
    let v2_payloads = wait_archive_payloads(&dir, |p| payload_has(p, b"hello-v2"));
    assert!(payload_has(&v2_payloads, b"hello-v2"), "rebuild carries v2");
    assert_ne!(v2_payloads, v1_payloads, "rebuild changed the ABC");
    assert_eq!(
        v2_payloads,
        clean_payloads(&dir),
        "rebuild == clean compile"
    );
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
    write_helper(&dir, &helper_as("hello-v1"));
    let mut child = WatchChild::spawn(&dir, &fixture_args(&dir, &["--watch".to_string()]));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );

    // Broken edit: diagnostic prints, process stays alive, no SWC
    // progress line for the failed iteration.
    write_helper(&dir, BROKEN_HELPER);
    assert!(
        child.wait_until(WAIT, |_, err| err.matches("Error:").count() >= 1),
        "broken-edit diagnostics: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(child.alive(), "still watching after a failed compile");
    assert_eq!(progress_lines(&child.stdout), 1, "no progress on error");

    // Fix edit: successful rebuild matching a clean compile.
    write_helper(&dir, &helper_as("hello-v3"));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "fix rebuild output: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(child.alive());
    let fixed_payloads = wait_archive_payloads(&dir, |p| payload_has(p, b"hello-v3"));
    assert_eq!(fixed_payloads, clean_payloads(&dir), "fix rebuild == clean");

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

#[test]
fn directory_mode_rebuilds_and_stays_idle() {
    let dir = scratch("directory");
    write_helper(&dir, &helper_as("hello-v1"));
    let out_dir = dir.join("outdir");
    let args: Vec<String> = vec![
        format!("-output={}", out_dir.display()),
        "-directory=true".to_string(),
        format!("-flexlib={}", dir.join("flexlib").display()),
        format!("-source-path={}", dir.join("src").display()),
        "-include-classes=com.dir.Helper".to_string(),
        "--watch".to_string(),
    ];
    let mut child = WatchChild::spawn(&dir, &args);
    let start = Instant::now();
    let v1 = loop {
        if let Some(payloads) = dir_payloads(&out_dir) {
            break payloads;
        }
        assert!(
            start.elapsed() < WAIT,
            "directory initial output: {} / {}",
            child.stdout,
            child.stderr
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(payload_has(&v1, b"hello-v1"));
    assert!(out_dir.join("catalog.xml").is_file(), "catalog written");
    let settled_catalog = std::fs::read(out_dir.join("catalog.xml")).expect("catalog");
    let settled_swf_meta = std::fs::metadata(out_dir.join("library.swf"))
        .expect("library.swf")
        .modified()
        .expect("mtime");

    // Idle: no retrigger loop from the directory-mode outputs.
    std::thread::sleep(Duration::from_millis(1200));
    assert!(child.alive());
    assert_eq!(
        std::fs::read(out_dir.join("catalog.xml")).expect("catalog"),
        settled_catalog,
        "no rebuild while idle (directory mode)"
    );
    assert_eq!(
        std::fs::metadata(out_dir.join("library.swf"))
            .expect("library.swf")
            .modified()
            .expect("mtime"),
        settled_swf_meta,
        "library.swf untouched while idle"
    );

    // Edit: rebuild rewrites the tree with the new body.
    write_helper(&dir, &helper_as("hello-v2"));
    let start = Instant::now();
    loop {
        if let Some(payloads) = dir_payloads(&out_dir)
            && payload_has(&payloads, b"hello-v2")
        {
            break;
        }
        assert!(
            start.elapsed() < WAIT,
            "directory rebuild output: {} / {}",
            child.stdout,
            child.stderr
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    child.signal("-INT");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(status.code(), Some(0), "SIGINT exits 0 after good rebuild");
}

/// Watch slice 4 refresh: root sources are re-seeded at each
/// baseline refresh. A new `-include-sources` member created in a
/// tree outside the scanned source-paths joins the build (and
/// the watched files) after the rebuild its sibling edit causes;
/// adoption rebuilds exactly once, then edits to the new root
/// trigger in their own right.
#[test]
fn new_include_sources_member_joins_after_refresh() {
    let dir = scratch("refresh");
    std::fs::create_dir_all(dir.join("flexlib/libs")).expect("flexlib/libs");
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::create_dir_all(dir.join("elsewhere")).expect("elsewhere");
    let write_elsewhere = |name: &str, class: &str, body: &str| {
        std::fs::write(
            dir.join("elsewhere").join(format!("{name}.as")),
            format!(
                "package {{ public class {class} {{ \
                 public function greet():String {{ return \"{body}\"; }} }} }}\n"
            ),
        )
        .expect("write elsewhere source");
    };
    write_elsewhere("Helper", "Helper", "v1");
    let args: Vec<String> = vec![
        format!("-output={}", dir.join("lib.swc").display()),
        format!("-flexlib={}", dir.join("flexlib").display()),
        format!("-source-path={}", dir.join("src").display()),
        "-include-sources=elsewhere".to_string(),
        "--watch".to_string(),
    ];
    let mut child = WatchChild::spawn(&dir, &args);
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );
    let v1 = archive_payloads(&dir);
    assert!(payload_has(&v1, b"v1"), "initial payloads carry Helper");
    assert!(
        !v1.iter().any(|(name, _)| name.ends_with("Other")),
        "Other does not exist yet"
    );

    // Create Other and edit the already-watched Helper in one
    // step: Helper's change triggers the rebuild, whose root
    // re-resolve (compile + spec refresh) adopts Other.
    write_elsewhere("Other", "Other", "other-v1");
    write_elsewhere("Helper", "Helper", "v2");
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "adoption rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    let v2 = wait_archive_payloads(&dir, |p| {
        p.iter().any(|(name, _)| name.ends_with("Other"))
            && payload_has(p, b"other-v1")
            && payload_has(p, b"v2")
    });
    let v2_names: Vec<&str> = v2.iter().map(|(name, _)| name.as_str()).collect();
    assert!(
        v2.iter().any(|(name, _)| name.ends_with("Other")),
        "refreshed roots include Other: {v2_names:?}"
    );
    assert!(payload_has(&v2, b"other-v1"), "Other body compiled in");

    // Adoption stability: triggering rebuild plus at most one
    // bounded recheck rebuild (baseline moved: Other joined the
    // watched files), then idle.
    std::thread::sleep(Duration::from_millis(1200));
    child.drain();
    assert_eq!(
        progress_lines(&child.stdout),
        3,
        "adoption rechecks at most once, then stable"
    );
    assert!(child.alive());

    // The adopted root is watched in its own right now.
    write_elsewhere("Other", "Other", "other-v2");
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 4),
        "adopted-root edit rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(
        payload_has(
            &wait_archive_payloads(&dir, |p| payload_has(p, b"other-v2")),
            b"other-v2"
        ),
        "edit to the adopted root rebuilds"
    );

    child.signal("-TERM");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(
        status.code(),
        Some(0),
        "SIGTERM exits with last-compile code"
    );
}
