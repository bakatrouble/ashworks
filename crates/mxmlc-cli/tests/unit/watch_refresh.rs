//! Per-iteration watched-set refresh tests (watch slice 4),
//! project mode: a source-path directory gained mid-watch via a
//! `flex.toml` edit joins the watched set after the rebuild that
//! edit triggered — edits inside it are ignored before adoption,
//! honored after, and adoption itself rebuilds exactly once.
//! Contract: `docs/workflow/incremental.md`, "Watch mode".

use std::path::Path;
use std::time::Duration;

use super::project_toml_run::{base_args, parse_swf};
use super::watch_harness::{
    WAIT, WatchChild, clean_dump, fixture_args, progress_lines, scratch, swf_dump, write_fixture,
    write_helper,
};

const MAIN_AS: &str = "package\n{\nimport flash.display.Sprite;\nimport helper.Helper;\n\
     public class TinyMain extends Sprite\n{\n\
     public var marker:String = new Helper().greet();\n\
     public function TinyMain() { super(); }\n}\n}\n";

fn helper_as(value: &str) -> String {
    format!(
        "package helper {{ public class Helper {{ \
         public function greet():String {{ return \"{value}\"; }} }} }}\n"
    )
}

fn write_project(proj: &Path, source_path: &str) {
    let text = format!(
        "[compiler]\nsource-path = [\"{source_path}\"]\n\n\
         [[target]]\nname = \"app\"\nmain = \"TinyMain.as\"\noutput = \"out.swf\"\n"
    );
    std::fs::write(proj.join("flex.toml"), text).expect("write flex.toml");
}

fn swf_contains(proj: &Path, needle: &[u8]) -> bool {
    let (buf, _) = parse_swf(&proj.join("out.swf"));
    buf.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn project_source_path_gain_mid_watch_is_adopted() {
    let root = scratch("proj-refresh");
    let proj = root.join("proj");
    let outside = root.join("outside");
    std::fs::create_dir_all(root.join("frameworks")).ok();
    std::fs::create_dir_all(proj.join("src1/helper")).expect("src1/helper");
    std::fs::create_dir_all(outside.join("helper")).expect("outside/helper");
    std::fs::write(proj.join("TinyMain.as"), MAIN_AS).expect("write TinyMain.as");
    std::fs::write(proj.join("src1/helper/Helper.as"), helper_as("src1-v1"))
        .expect("write src1 Helper");
    std::fs::write(outside.join("helper/Helper.as"), helper_as("outside-v1"))
        .expect("write outside Helper");
    write_project(&proj, "src1");

    let mut args = base_args(&root);
    args.push(format!("--project={}", proj.join("flex.toml").display()));
    args.push("--watch".to_string());
    let mut child = WatchChild::spawn(&proj, &args);
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(swf_contains(&proj, b"src1-v1"), "initial build uses src1");
    assert!(child.alive());

    // Outside the entry watched set: editing it alone is invisible.
    std::fs::write(outside.join("helper/Helper.as"), helper_as("outside-v2")).unwrap();
    std::thread::sleep(Duration::from_millis(900));
    child.drain();
    assert_eq!(
        progress_lines(&child.stdout),
        1,
        "unwatched outside tree must not trigger"
    );
    assert!(child.alive());

    // The pivot edit: flex.toml gains the outside dir as its
    // source-path. This rebuilds once (project file is watched)
    // and the refreshed spec adopts the new tree as baseline.
    write_project(&proj, "../outside");
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "adoption rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(
        swf_contains(&proj, b"outside-v2"),
        "adoption build resolves helper from the new source-path"
    );

    // Adoption stability: the triggering rebuild plus at most
    // one bounded recheck rebuild (baseline moved: new tree in
    // the refreshed spec), then idle — never a loop.
    std::thread::sleep(Duration::from_millis(1200));
    child.drain();
    assert_eq!(
        progress_lines(&child.stdout),
        3,
        "adoption rechecks at most once, then stable"
    );
    assert!(child.alive());

    // Now the refreshed tree is watched in its own right.
    std::fs::write(outside.join("helper/Helper.as"), helper_as("outside-v3")).unwrap();
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 4),
        "refreshed-tree edit rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(
        swf_contains(&proj, b"outside-v3"),
        "edit inside the adopted tree rebuilds"
    );

    child.signal("-INT");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(
        status.code(),
        Some(0),
        "SIGINT after good iterations exits 0"
    );
}

/// Slice-5 backend parity: a burst of 10 rapid writes settles
/// into exactly one rebuild carrying the final content, under
/// either backend (default native on unix; polling via env).
#[test]
fn burst_of_rapid_writes_settles_to_one_rebuild() {
    let dir = scratch("burst");
    write_fixture(&dir, "hello-v1");
    let mut child = WatchChild::spawn(&dir, &fixture_args(&dir, &["--watch".to_string()]));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );
    for i in 0..10 {
        write_helper(
            &dir,
            &super::watch_harness::helper_as(&format!("burst-{i}")),
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "burst rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    // Settled: no further rebuilds from the burst tail.
    std::thread::sleep(Duration::from_millis(2000));
    child.drain();
    assert!(child.alive());
    assert_eq!(
        progress_lines(&child.stdout),
        2,
        "10 rapid writes coalesced into exactly one rebuild"
    );
    assert_eq!(
        swf_dump(&dir),
        clean_dump(&dir),
        "burst rebuild == clean compile of the final content"
    );
    child.signal("-INT");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(status.code(), Some(0));
}

/// Slice-5 backend parity: deleting the watched source tree is
/// one failed iteration (diagnostics, still alive), recreating
/// it rebuilds successfully — same as the polling engine.
#[test]
fn deleted_tree_fails_iteration_then_recreate_rebuilds() {
    let dir = scratch("deltree");
    write_fixture(&dir, "hello-v1");
    let mut child = WatchChild::spawn(&dir, &fixture_args(&dir, &["--watch".to_string()]));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );
    std::fs::remove_dir_all(dir.join("src")).expect("remove src tree");
    assert!(
        child.wait_until(WAIT, |_, err| err.matches("Error:").count() >= 1),
        "deleted-tree diagnostics: {} / {}",
        child.stdout,
        child.stderr
    );
    assert!(child.alive(), "still watching after the failed iteration");
    write_fixture(&dir, "hello-v2");
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "recreate rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    assert_eq!(swf_dump(&dir), clean_dump(&dir), "recreated == clean");
    child.signal("-TERM");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(
        status.code(),
        Some(0),
        "SIGTERM exits with last-compile code"
    );
}

/// Slice 6: snapshot hashing goes parallel above 256 files.
/// A 300-file tree still rebuilds deterministically (parallel
/// completion order must not flap snapshot equality: idle
/// stays idle, and the edit rebuild equals a clean compile).
#[test]
fn large_tree_parallel_snapshot_rebuilds_deterministically() {
    let dir = scratch("bigtree");
    write_fixture(&dir, "hello-v1");
    let filler = dir.join("src").join("filler");
    std::fs::create_dir_all(&filler).expect("filler dir");
    for i in 0..300 {
        std::fs::write(
            filler.join(format!("F{i:03}.as")),
            format!("package filler {{ public class F{i:03} {{ public var x:int = {i}; }} }}\n"),
        )
        .unwrap();
    }
    let mut child = WatchChild::spawn(&dir, &fixture_args(&dir, &["--watch".to_string()]));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 1),
        "initial output: {} / {}",
        child.stdout,
        child.stderr
    );
    std::thread::sleep(Duration::from_millis(900));
    child.drain();
    assert_eq!(
        progress_lines(&child.stdout),
        1,
        "parallel snapshots must not flap while idle"
    );
    write_helper(&dir, &super::watch_harness::helper_as("hello-v2"));
    assert!(
        child.wait_until(WAIT, |out, _| progress_lines(out) >= 2),
        "large-tree rebuild: {} / {}",
        child.stdout,
        child.stderr
    );
    assert_eq!(
        swf_dump(&dir),
        clean_dump(&dir),
        "large-tree rebuild == clean compile"
    );
    std::thread::sleep(Duration::from_millis(900));
    child.drain();
    assert_eq!(progress_lines(&child.stdout), 2, "stable after rebuild");
    child.signal("-INT");
    let (status, _, _) = child.finish(WAIT);
    assert_eq!(status.code(), Some(0));
}
