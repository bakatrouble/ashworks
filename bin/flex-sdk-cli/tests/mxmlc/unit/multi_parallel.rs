//! Parallel multi-target loop (FLEX-1 slice 40): at `-jobs > 1`
//! application targets compile concurrently, but outputs,
//! stdout/stderr replay and the exit aggregation stay in argv
//! order — jobs=1 vs jobs=4 must be identical. Shapes include a
//! slow first target (completion-order race probe), a failing
//! target mid-list, a missing target, a library target, and
//! same-class-name targets in different directories (shared-load
//! template built under concurrent lock contention).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::io::Write as _;
use std::time::Instant;

use super::multi_target::{base_args, exit_n, masked_tag_dump, run_raw, scratch, write_as};

/// Mask the `(N bytes)` counts in per-target stdout: the SWF
/// ProductInfo timestamp makes compressed lengths run-volatile
/// even between two serial runs (see `jobs_equivalence`).
fn mask_byte_counts(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find(" (") {
        let Some(close_rel) = rest[open..].find(" bytes)") else {
            break;
        };
        let digits = &rest[open + 2..open + close_rel];
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            break;
        }
        out.push_str(&rest[..open + 2]);
        out.push_str("<N>");
        rest = &rest[open + close_rel + " bytes)".len()..];
    }
    out.push_str(rest);
    out
}

fn write_big(dir: &std::path::Path, rel: &str, class: &str, methods: usize) -> std::path::PathBuf {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("mkdir");
    }
    let mut f = std::fs::File::create(&path).expect("create source");
    write!(f, "package {{ public class {class} {{").expect("write source");
    for i in 0..methods {
        write!(
            f,
            " public function m{i}():int {{ var x{i}:int = {i}; return x{i}; }}"
        )
        .expect("write method");
    }
    writeln!(f, " }} }}").expect("write source");
    path
}

fn write_broken(dir: &std::path::Path) -> std::path::PathBuf {
    let path = dir.join("Broken.as");
    std::fs::write(
        &path,
        "package { public class Broken { public function broken( { } } }\n",
    )
    .expect("write broken source");
    path
}

struct MultiRun {
    exit: u32,
    stdout: String,
    stderr: String,
    dumps: Vec<Option<Vec<String>>>,
}

fn run_multi(
    dir: &std::path::Path,
    jobs: &str,
    specs: &[(String, std::path::PathBuf)],
) -> MultiRun {
    let mut args = base_args(dir);
    args.push(format!("-jobs={jobs}"));
    for (raw, _) in specs {
        args.push(format!("--target={raw}"));
    }
    let (code, out, err) = run_raw(&args);
    let dumps = specs
        .iter()
        .map(|(_, output)| {
            output
                .is_file()
                .then(|| masked_tag_dump(&std::fs::read(output).expect("read output")))
        })
        .collect();
    MultiRun {
        exit: exit_n(code),
        stdout: mask_byte_counts(&out),
        stderr: err,
        dumps,
    }
}

fn remove_outputs(specs: &[(String, std::path::PathBuf)]) {
    for (_, output) in specs {
        if output.is_file() {
            std::fs::remove_file(output).expect("remove output");
        }
    }
}

#[test]
fn multi_parallel_jobs1_vs_jobs4_identical_with_failing_middle() {
    let dir = scratch("parallel");
    let big = write_big(&dir, "Big.as", "Big", 250);
    let broken = write_broken(&dir);
    let good = write_as(&dir, "Good.as", "Good");
    let missing = dir.join("Missing.as");
    let lib = write_as(&dir, "Lib.as", "Lib");
    let out_big = dir.join("Big.swf");
    let out_broken = dir.join("Broken.swf");
    let out_good = dir.join("Good.swf");
    let out_missing = dir.join("Missing.swf");
    let out_lib = dir.join("Lib.swc");
    // Argv order: slow-good, syntax-broken, good, missing, library.
    // The broken/missing/library diagnostics must surface in this
    // order at jobs=4 even though the broken and missing targets
    // finish long before the big one.
    let specs: Vec<(String, std::path::PathBuf)> = vec![
        (
            format!("{}={}", big.display(), out_big.display()),
            out_big.clone(),
        ),
        (
            format!("{}={}", broken.display(), out_broken.display()),
            out_broken.clone(),
        ),
        (
            format!("{}={}", good.display(), out_good.display()),
            out_good.clone(),
        ),
        (
            format!("{}={}", missing.display(), out_missing.display()),
            out_missing.clone(),
        ),
        (
            format!("library:{}={}", lib.display(), out_lib.display()),
            out_lib.clone(),
        ),
    ];

    let serial = run_multi(&dir, "1", &specs);
    assert_ne!(
        serial.exit, 0,
        "failing targets must aggregate: {}",
        serial.stderr
    );
    assert!(serial.dumps[0].is_some(), "big target must compile");
    assert!(serial.dumps[1].is_none(), "broken target writes no output");
    assert!(serial.dumps[2].is_some(), "good target must compile");
    assert!(serial.dumps[3].is_none(), "missing target writes no output");
    assert!(serial.dumps[4].is_none(), "library target writes no output");
    let broken_at = serial.stderr.find("Broken.as").expect("broken diagnostic");
    let missing_at = serial
        .stderr
        .find("Missing.as")
        .expect("missing diagnostic");
    let library_at = serial
        .stderr
        .find("library targets are not supported")
        .expect("library diagnostic");
    assert!(
        broken_at < missing_at && missing_at < library_at,
        "argv-order diagnostics: {}",
        serial.stderr
    );

    remove_outputs(&specs);
    let parallel = run_multi(&dir, "4", &specs);
    assert_eq!(parallel.exit, serial.exit, "exit aggregation differs");
    assert_eq!(parallel.stdout, serial.stdout, "stdout differs");
    assert_eq!(
        parallel.stderr, serial.stderr,
        "stderr (diagnostic order) differs"
    );
    assert_eq!(parallel.dumps, serial.dumps, "outputs differ");
}

#[test]
fn multi_parallel_same_classname_targets_identical() {
    // Same class name in two source dirs, compiled concurrently:
    // per-target source-path seeding and the shared-loads lock
    // (first worker builds the templates) must not leak across
    // targets.
    let dir = scratch("parallel-dirs");
    let one = write_as(&dir, "one/App.as", "App");
    let two = write_as(&dir, "two/App.as", "App");
    let out_one = dir.join("out1/App.swf");
    let out_two = dir.join("out2/App.swf");
    std::fs::create_dir_all(dir.join("out1")).expect("mkdir out1");
    std::fs::create_dir_all(dir.join("out2")).expect("mkdir out2");
    let specs: Vec<(String, std::path::PathBuf)> = vec![
        (
            format!("{}={}", one.display(), out_one.display()),
            out_one.clone(),
        ),
        (
            format!("{}={}", two.display(), out_two.display()),
            out_two.clone(),
        ),
    ];

    let serial = run_multi(&dir, "1", &specs);
    assert_eq!(serial.exit, 0, "serial failed: {}", serial.stderr);
    remove_outputs(&specs);
    let parallel = run_multi(&dir, "4", &specs);
    assert_eq!(parallel.exit, 0, "parallel failed: {}", parallel.stderr);
    assert_eq!(parallel.stdout, serial.stdout, "stdout differs");
    assert_eq!(parallel.stderr, serial.stderr, "stderr differs");
    assert_eq!(parallel.dumps, serial.dumps, "outputs differ");
}

#[test]
fn multi_parallel_jobs32_capped_identical() {
    // Slice 41 nested-pool cap: jobs=32 admits outer=min(32, app
    // targets) workers with inner jobs divided by the outer count
    // (6 targets here: outer 6, inner 6 — aggregate pool threads
    // bounded near 32 instead of 32x32). Results must stay
    // identical to the serial run, failing target included.
    let dir = scratch("parallel-32");
    let mut specs: Vec<(String, std::path::PathBuf)> = Vec::new();
    for i in 0..6 {
        let src = write_big(&dir, &format!("Cap{i}.as"), &format!("Cap{i}"), 250);
        let out = dir.join(format!("Cap{i}.swf"));
        specs.push((format!("{}={}", src.display(), out.display()), out));
        if i == 2 {
            let broken = write_broken(&dir);
            let out_broken = dir.join("Broken.swf");
            specs.push((
                format!("{}={}", broken.display(), out_broken.display()),
                out_broken,
            ));
        }
    }

    let serial = run_multi(&dir, "1", &specs);
    assert_ne!(
        serial.exit, 0,
        "broken target must aggregate: {}",
        serial.stderr
    );
    remove_outputs(&specs);
    let t0 = Instant::now();
    let parallel = run_multi(&dir, "32", &specs);
    let parallel_elapsed = t0.elapsed();
    eprintln!(
        "multi-target jobs=32 capped wall: {parallel_elapsed:?} (6 targets x 250 methods + broken)"
    );
    assert_eq!(parallel.exit, serial.exit, "exit aggregation differs");
    assert_eq!(parallel.stdout, serial.stdout, "stdout differs");
    assert_eq!(parallel.stderr, serial.stderr, "stderr differs");
    assert_eq!(parallel.dumps, serial.dumps, "outputs differ");
}

#[test]
fn multi_parallel_timing_note() {
    // Printed, not asserted (box noise): sequential vs jobs=4
    // and capped jobs=32 wall time on an 8-target multi compile.
    // Identity is asserted like the other multi tests.
    let dir = scratch("parallel-timing");
    let mut specs: Vec<(String, std::path::PathBuf)> = Vec::new();
    for i in 0..8 {
        let src = write_big(&dir, &format!("Big{i}.as"), &format!("Big{i}"), 250);
        let out = dir.join(format!("Big{i}.swf"));
        specs.push((format!("{}={}", src.display(), out.display()), out));
    }

    let t0 = Instant::now();
    let serial = run_multi(&dir, "1", &specs);
    let serial_elapsed = t0.elapsed();
    assert_eq!(serial.exit, 0, "serial failed: {}", serial.stderr);
    remove_outputs(&specs);
    let t0 = Instant::now();
    let parallel = run_multi(&dir, "4", &specs);
    let parallel_elapsed = t0.elapsed();
    eprintln!(
        "multi-target timing: 8 targets x 250 methods jobs=1 {serial_elapsed:?} jobs=4 {parallel_elapsed:?}"
    );
    assert_eq!(parallel.exit, 0, "parallel failed: {}", parallel.stderr);
    assert_eq!(parallel.stderr, serial.stderr, "stderr differs");
    assert_eq!(parallel.dumps, serial.dumps, "outputs differ");

    // Slice 41: capped jobs=32 on the same shape (outer 8,
    // inner 4) — printed wall only, identity asserted.
    remove_outputs(&specs);
    let t0 = Instant::now();
    let capped = run_multi(&dir, "32", &specs);
    let capped_elapsed = t0.elapsed();
    eprintln!("multi-target timing jobs=32 capped: {capped_elapsed:?}");
    assert_eq!(capped.exit, 0, "capped failed: {}", capped.stderr);
    assert_eq!(capped.stdout, serial.stdout, "stdout differs at jobs=32");
    assert_eq!(capped.stderr, serial.stderr, "stderr differs at jobs=32");
    assert_eq!(capped.dumps, serial.dumps, "outputs differ at jobs=32");
}
