//! Parallel multi-target loop (FLEX-1 slice 40): at `-jobs > 1`
//! application targets compile concurrently, but outputs,
//! stdout/stderr replay and the exit aggregation stay in argv
//! order (pinned absolutely at jobs=4/32). Shapes include a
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

use super::multi_target::{base_args, exit_n, masked_tag_dump, run_raw, scratch, write_as};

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
    let (code, _out, err) = run_raw(&args);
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
        stderr: err,
        dumps,
    }
}

#[test]
fn multi_parallel_failing_middle_diagnostics_in_argv_order() {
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

    let outcome = run_multi(&dir, "4", &specs);
    assert_ne!(
        outcome.exit, 0,
        "failing targets must aggregate: {}",
        outcome.stderr
    );
    assert!(outcome.dumps[0].is_some(), "big target must compile");
    assert!(outcome.dumps[1].is_none(), "broken target writes no output");
    assert!(outcome.dumps[2].is_some(), "good target must compile");
    assert!(
        outcome.dumps[3].is_none(),
        "missing target writes no output"
    );
    assert!(
        outcome.dumps[4].is_none(),
        "library target writes no output"
    );
    let broken_at = outcome.stderr.find("Broken.as").expect("broken diagnostic");
    let missing_at = outcome
        .stderr
        .find("Missing.as")
        .expect("missing diagnostic");
    let library_at = outcome
        .stderr
        .find("library targets are not supported")
        .expect("library diagnostic");
    assert!(
        broken_at < missing_at && missing_at < library_at,
        "argv-order diagnostics: {}",
        outcome.stderr
    );
}

#[test]
fn multi_parallel_same_classname_targets() {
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

    let outcome = run_multi(&dir, "4", &specs);
    assert_eq!(outcome.exit, 0, "parallel failed: {}", outcome.stderr);
    assert!(
        outcome.dumps.iter().all(Option::is_some),
        "both same-classname targets compile: {:?}",
        outcome
            .dumps
            .iter()
            .map(Option::is_some)
            .collect::<Vec<_>>()
    );
}

#[test]
fn multi_parallel_jobs32_capped() {
    // Slice 41 nested-pool cap: jobs=32 admits outer=min(32, app
    // targets) workers with inner jobs divided by the outer count
    // (6 targets here: outer 6, inner 6 — aggregate pool threads
    // bounded near 32 instead of 32x32), failing target included.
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

    let outcome = run_multi(&dir, "32", &specs);
    assert_ne!(
        outcome.exit, 0,
        "broken target must aggregate: {}",
        outcome.stderr
    );
    // Six big targets compile; the broken target (index 3) writes none.
    assert_eq!(outcome.dumps.len(), 7);
    assert!(outcome.dumps[3].is_none(), "broken target writes no output");
    assert!(
        outcome
            .dumps
            .iter()
            .enumerate()
            .all(|(i, d)| i == 3 || d.is_some()),
        "all capped targets compile: {:?}",
        outcome
            .dumps
            .iter()
            .map(Option::is_some)
            .collect::<Vec<_>>()
    );
}
