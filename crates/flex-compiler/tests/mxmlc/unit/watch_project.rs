//! Project-mode `--watch` tests (slice 3): explicit `--project`
//! and auto-discovered `flex.toml` watch loops over the ordinary
//! project runner. Spawned-binary, exact-PID signals, bounded
//! output waits (same harness as slice 1). Contract:
//! `docs/workflow/incremental.md`, "Watch mode".

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use super::project_toml_run::{base_args, parse_swf};
use super::watch_harness::{
    WAIT, WatchChild, exe, normalize_progress, progress_lines, scratch, swf_dump,
};

fn tiny_as(marker: &str) -> String {
    format!(
        "package\n{{\nimport flash.display.Sprite;\n\
         public class TinyMain extends Sprite\n{{\n\
         public var marker:String = \"{marker}\";\n\
         public function TinyMain() {{ super(); }}\n}}\n}}\n"
    )
}

const BROKEN_AS: &str = "package { import com.example.Missing; public class TinyMain {";

fn write_project(dir: &Path, frame_rate: u32, targets: &[(&str, &str, &str)]) {
    let mut text = format!("[compiler]\ndefault-frame-rate = {frame_rate}\n");
    for (name, main, output) in targets {
        let _ = write!(
            text,
            "\n[[target]]\nname = \"{name}\"\nmain = \"{main}\"\noutput = \"{output}\"\n"
        );
    }
    std::fs::write(dir.join("flex.toml"), text).expect("write flex.toml");
}

fn write_tiny(dir: &Path, marker: &str) {
    std::fs::create_dir_all(dir.join("frameworks")).ok();
    std::fs::write(dir.join("TinyMain.as"), tiny_as(marker)).expect("write TinyMain.as");
}

/// Project-mode argv: hermetic base + explicit `--project` + extras.
fn project_args(dir: &Path, extra: &[String]) -> Vec<String> {
    let mut args = base_args(dir);
    args.push(format!("--project={}", dir.join("flex.toml").display()));
    args.extend(extra.iter().cloned());
    args
}

fn run_binary(dir: &Path, args: &[String]) -> std::process::Output {
    Command::new(exe())
        .arg("mxmlc")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run mxmlc (ashworks-compat)")
}

fn frame_rate(dir: &Path, swf: &str) -> f32 {
    parse_swf(&dir.join(swf)).1.2
}

/// Wait until the accumulated stderr `Error:` count is unchanged
/// across three 100 ms polls (bounded at 10 s): the broken
/// iteration's full diagnostic block has landed and the engine
/// has registered it as `last`. Replaces fixed settle sleeps
/// (slice-6 addendum): no output exists to poll for during the
/// registration window itself, so count stability is the proxy.
fn wait_error_count_stable(child: &mut WatchChild) -> usize {
    let start = Instant::now();
    let mut last_count: Option<usize> = None;
    let mut stable_polls = 0;
    loop {
        child.drain();
        let count = child.stderr.matches("Error:").count();
        if last_count == Some(count) {
            stable_polls += 1;
        } else {
            stable_polls = 0;
            last_count = Some(count);
        }
        if stable_polls >= 3 {
            return count;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "stderr Error count never settled at {count}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn explicit_project_initial_matches_non_watch_and_sigint_exits_zero() {
    let dir = scratch("proj-initial");
    write_tiny(&dir, "v1");
    write_project(&dir, 30, &[("app", "TinyMain.as", "out.swf")]);

    let plain = run_binary(&dir, &project_args(&dir, &[]));
    assert_eq!(plain.status.code(), Some(0), "non-watch stderr");
    let plain_out = String::from_utf8_lossy(&plain.stdout).into_owned();
    let plain_err = String::from_utf8_lossy(&plain.stderr).into_owned();
    let plain_dump = swf_dump(&dir);
    assert_eq!(frame_rate(&dir, "out.swf"), 30.0);
    std::fs::remove_file(dir.join("out.swf")).ok();

    let mut child = WatchChild::spawn(&dir, &project_args(&dir, &["--watch".to_string()]));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(child.alive(), "project watch stays alive");
    assert_eq!(
        swf_dump(&dir),
        plain_dump,
        "initial SWF == non-watch project SWF"
    );
    assert_eq!(frame_rate(&dir, "out.swf"), 30.0);

    child.signal("-INT");
    let (status, out, err) = child.finish(WAIT);
    assert_eq!(
        status.code(),
        Some(0),
        "SIGINT after good iteration exits 0"
    );
    assert_eq!(
        normalize_progress(&out),
        normalize_progress(&plain_out),
        "initial stdout == non-watch project stdout"
    );
    assert_eq!(err, plain_err, "initial stderr == non-watch project stderr");
}

#[test]
fn source_and_project_file_edits_rebuild() {
    let dir = scratch("proj-edits");
    write_tiny(&dir, "v1");
    write_project(&dir, 30, &[("app", "TinyMain.as", "out.swf")]);
    let mut child = WatchChild::spawn(&dir, &project_args(&dir, &["--watch".to_string()]));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );
    let v1_dump = swf_dump(&dir);

    // (b) Source edit in the project tree.
    write_tiny(&dir, "v2");
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "source-edit rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    let v2_dump = swf_dump(&dir);
    assert_ne!(v2_dump, v1_dump, "source edit changed the SWF");
    let plain = run_binary(&dir, &project_args(&dir, &[]));
    assert_eq!(plain.status.code(), Some(0), "clean project stderr");
    assert_eq!(v2_dump, swf_dump(&dir), "rebuild == clean project compile");
    std::fs::remove_file(dir.join("out.swf")).ok();

    // (c) Project-file edit: flip a compiler option, honored next
    // iteration (frame rate is visible in the SWF header).
    write_project(&dir, 12, &[("app", "TinyMain.as", "out.swf")]);
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 3),
        "project-edit rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    assert_eq!(frame_rate(&dir, "out.swf"), 12.0, "option flip honored");

    // (c) Project-file edit: add a second target.
    std::fs::write(
        dir.join("Other.as"),
        "package { import flash.display.Sprite; public class Other extends Sprite { public function Other() { super(); } } }\n",
    )
    .expect("write Other.as");
    write_project(
        &dir,
        12,
        &[
            ("app", "TinyMain.as", "out.swf"),
            ("two", "Other.as", "two.swf"),
        ],
    );
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 5),
        "added-target rebuild (2 compiles): {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(dir.join("two.swf").is_file(), "new target compiled");
    assert!(child.alive());

    child.signal("-TERM");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(
        status.code(),
        Some(0),
        "SIGTERM exits with last iteration code"
    );
}

#[test]
fn broken_edit_stays_alive_fix_succeeds_interrupt_matches_non_watch() {
    let dir = scratch("proj-broken");
    write_tiny(&dir, "v1");
    write_project(&dir, 30, &[("app", "TinyMain.as", "out.swf")]);
    let mut child = WatchChild::spawn(&dir, &project_args(&dir, &["--watch".to_string()]));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );

    // (d) Broken edit: diagnostics, still alive, no new progress.
    std::fs::write(dir.join("TinyMain.as"), BROKEN_AS).unwrap();
    assert!(
        child.wait_until(WAIT, |_, err| err.matches("Error:").count() >= 1),
        "broken diagnostics: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(child.alive(), "still watching after a failed iteration");
    assert_eq!(progress_lines(&child.stdout), 1, "no progress on error");
    // The broken iteration can print several `Error:` lines; count
    // them once settled so the second-break wait below is exact.
    let first_error_count = wait_error_count_stable(&mut child);
    assert!(first_error_count >= 1);

    // Fix edit: successful rebuild.
    write_tiny(&dir, "v3");
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "fix rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(child.alive());

    // Break again and interrupt: exit code equals the aggregate
    // code a non-watch project run produces for the same source.
    std::fs::write(dir.join("TinyMain.as"), BROKEN_AS).unwrap();
    assert!(
        child.wait_until(WAIT, |_, err| err.matches("Error:").count()
            > first_error_count),
        "second broken diagnostics: {} / {}",
        child.stdout,
        child.stderr
    );
    // Let the failed iteration finish registering as `last` before
    // interrupting (an interrupt in the debounce window would
    // faithfully report the previous good compile instead).
    let _ = wait_error_count_stable(&mut child);
    child.signal("-INT");
    let (status, _, _) = child.finish(WAIT);
    let plain = run_binary(&dir, &project_args(&dir, &[]));
    assert_eq!(
        status.code(),
        plain.status.code(),
        "SIGINT exit == last iteration aggregate (non-watch code)"
    );
    assert_ne!(status.code(), Some(0), "broken last iteration is nonzero");
}

#[test]
fn discovered_project_watch_runs() {
    let dir = scratch("proj-discover");
    write_tiny(&dir, "v1");
    write_project(&dir, 30, &[("app", "TinyMain.as", "out.swf")]);
    // No --project, no file-spec: discovery from the cwd (the
    // spawned child's working directory is the project root).
    let mut args = base_args(&dir);
    args.push("-watch".to_string());
    let mut child = WatchChild::spawn(&dir, &args);
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "discovered initial output: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(dir.join("out.swf").is_file(), "discovered target compiled");
    write_tiny(&dir, "v2");
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "discovered rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    child.signal("-TERM");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(status.code(), Some(0));
}

#[test]
fn project_watch_with_cli_file_spec_runs() {
    let dir = scratch("proj-filespec");
    write_tiny(&dir, "v1");
    write_project(&dir, 30, &[("app", "TinyMain.as", "out.swf")]);
    let main = dir.join("TinyMain.as").to_string_lossy().into_owned();
    let mut args = project_args(&dir, &["--watch".to_string()]);
    args.push(main);
    let mut child = WatchChild::spawn(&dir, &args);
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "filespec initial output: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(dir.join("out.swf").is_file());
    write_tiny(&dir, "v2");
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "filespec rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    child.signal("-INT");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(status.code(), Some(0));
}

#[test]
fn project_watch_composition_rejections() {
    let dir = scratch("proj-compose");
    write_tiny(&dir, "v1");
    write_project(&dir, 30, &[("app", "TinyMain.as", "out.swf")]);
    let main = dir.join("TinyMain.as").to_string_lossy().into_owned();
    let cases: Vec<(Vec<String>, &str, bool)> = vec![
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
            vec!["--watch".into(), main.clone(), main.clone()],
            "--watch requires exactly one file-spec",
            false,
        ),
        // Project-mode rejections print the text shape even under a
        // structured format: project handling precedes the driver's
        // structured-capture wrap (as for open/parse errors today).
        (
            vec!["--watch".into(), "--diagnostics-format=json".into()],
            "--watch may not be used with structured diagnostics",
            false,
        ),
    ];
    for (extra, needle, in_stdout) in cases {
        let child = WatchChild::spawn(&dir, &project_args(&dir, &extra));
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
