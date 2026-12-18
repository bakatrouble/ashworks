//! Slice-13 catalog-loop seam (FLEX-1): the parse-based
//! catalog build (`library::build` per-root `compile_unit`)
//! honors `-jobs` like the driver compile. Identity
//! jobs=1 vs jobs=32 (normalized catalog, first-error
//! string) plus a printed wall note on a 40-file library.
//! Timing is printed, never asserted.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

use flex_sdk_cli::compc::args::CompcArgs;
use flex_sdk_cli::compc::config::Config;
use flex_sdk_cli::compc::library;
use flex_sdk_cli::compc::roots::{RootSource, Roots};

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("compc-catalog-jobs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("proj")).unwrap();
    dir
}

fn set_mtime(path: &Path, secs: u64) {
    let time = UNIX_EPOCH + Duration::from_secs(secs);
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(time))
        .unwrap();
}

fn write_roots(dir: &Path, n: usize, bad_at: Option<usize>) -> Vec<RootSource> {
    let mut roots = Vec::new();
    for i in 0..n {
        let path = dir.join(format!("proj/U{i}.as"));
        let text = if Some(i) == bad_at {
            "package proj { public class Bad { public function broken( { } }".to_string()
        } else if i == 0 {
            "package proj { public class U0 { public var seed:int = 0; \
             public function step():int { return seed + 1; } } }"
                .to_string()
        } else {
            format!(
                "package proj {{ import proj.U{}; public class U{i} extends U{} {{ \
                 public var prev:U{}; \
                 public function step():int {{ return prev.step() + {i}; }} \
                 public function label():String {{ var s:String = \"\"; \
                 for (var k:int = 0; k < 8; k++) {{ s = s + k; }} return s; }} }} }}",
                i - 1,
                i - 1,
                i - 1
            )
        };
        std::fs::write(&path, text).unwrap();
        set_mtime(&path, 1_700_000_000);
        roots.push(RootSource {
            path,
            qname: format!("proj:U{i}"),
            source_name: format!("proj/U{i}"),
        });
    }
    roots
}

/// Normalize volatile catalog fields: script `mod` stamps
/// and the `<digest>` value (SHA-256 over the zip bytes,
/// whose entry timestamps are volatile between builds).
fn normalize_mods(catalog: &str) -> String {
    let mut out = String::with_capacity(catalog.len());
    let mut rest = catalog;
    while let Some(at) = rest.find("mod=\"").map(|i| (i, 5)).or_else(|| {
        rest.find("value=\"")
            .filter(|_| rest.contains("<digest"))
            .map(|i| (i, 7))
    }) {
        out.push_str(&rest[..at.0 + at.1]);
        rest = &rest[at.0 + at.1..];
        let end = rest.find('"').unwrap();
        out.push('X');
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn build_once(
    dir: &Path,
    tag: &str,
    jobs: Option<&str>,
    roots: Vec<RootSource>,
) -> (Duration, Result<String, String>) {
    let out = dir.join(format!("out-{tag}"));
    let args = CompcArgs {
        output: Some(out.to_string_lossy().into_owned()),
        directory: true,
        jobs: jobs.map(str::to_string),
        ..CompcArgs::default()
    };
    let config = Config {
        flexlib: dir.join("no-flexlib").to_string_lossy().into_owned(),
        target_player: "11.1".to_string(),
        locales: Vec::new(),
        library_path: Vec::new(),
        keep_as3_metadata: Vec::new(),
        debug: true,
        omit_trace_statements: true,
        optimize: true,
        strict: true,
        allow_source_path_overlap: false,
        benchmark: false,
        benchmark_compiler_details: 0,
        texts: Vec::new(),
    };
    let roots = Roots {
        sources: roots,
        components: Vec::new(),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    let t0 = Instant::now();
    let built = library::build(&args, &config, &roots, &mut stdout, &mut stderr);
    let elapsed = t0.elapsed();
    let outcome = built.map(|()| {
        normalize_mods(&std::fs::read_to_string(out.join("catalog.xml")).expect("catalog written"))
    });
    (elapsed, outcome)
}

#[test]
fn catalog_loop_jobs32_identical_and_timing_note() {
    let dir = scratch("jobs");
    let roots = || write_roots(&dir, 40, None);
    let (t_serial, serial) = build_once(&dir, "serial", None, roots());
    let (t_parallel, parallel) = build_once(&dir, "parallel", Some("32"), roots());
    eprintln!("catalog loop (40 files): jobs=1 {t_serial:?} jobs=32 {t_parallel:?}");
    assert_eq!(serial, parallel);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn catalog_loop_error_first_in_roots_order() {
    let dir = scratch("err");
    let roots = || write_roots(&dir, 6, Some(2));
    let serial = build_once(&dir, "serial", None, roots()).1;
    let parallel = build_once(&dir, "parallel", Some("32"), roots()).1;
    assert!(serial.is_err(), "expected build failure: {serial:?}");
    assert_eq!(serial, parallel);
    let _ = std::fs::remove_dir_all(&dir);
}
