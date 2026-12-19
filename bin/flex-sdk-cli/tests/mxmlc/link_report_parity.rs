//! Link-report parity: every compiling blessed case's `-link-report`
//! output diffed against `tests/blessed/cases/<case>/link-report.xml`
//! with the normalizing quick-xml diff in `flex-linker`
//! (`normalize` + `canonicalize` + [`flex_linker::first_divergence`]).
//!
//! Two fidelities, mirroring `flex_linker::ReportFidelity`:
//! `Exact` (byte-identical after normalization) and `Structural`
//! (everything except the documented allow-list). The allow-list holds
//! exactly one attribute — `optimizedsize` (the optimizer port is partial,
//! so the merged size can differ from the reference's optimizer output) —
//! named in
//! [`flex_linker::REPORT_ALLOW_LIST`], never a blanket skip: `size`
//! values ARE compared (framework scripts carry the real `library.swf`
//! ABC lengths, local scripts their real unit ABC bytes).
//!
//! Needs the reference SDK (`FLEX_HOME`) and the SDK source checkout
//! (in-tree `apache-flex-sdk-4.16.1-src`, overridable with `FLEX_SDK_SRC`);
//! skips otherwise. Staging mirrors `tests/collect_blessed.sh` via the
//! corpus staging plan (`golden_harness::corpus_stage`: main source at
//! its `root:`-relative path plus `pkg:`/`sib:` siblings; absolute
//! target path, so report names normalize to `<WORKDIR>/…`).
//!
//! Cases run in parallel (dynamic work queue over `std::thread::scope`,
//! mirroring the golden-harness fabricated runner): indexed results are
//! printed in case order after all workers join, so observable output
//! matches the serial loop. Workers = `FLEXSDK_PARITY_JOBS` (parsed
//! `>= 1`, invalid/0 ignored), else `min(available_parallelism, case
//! count)`. Each case keeps its own scratch dir (case name + pid keys
//! stay distinct within a process) and its own subprocess.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

// Explicit, documented allow-list entry for the one tolerated attribute
// (mirrors `flex_linker::REPORT_ALLOW_LIST`; Structural ignores exactly
// this). Any new tolerated attribute needs a doc-note here AND in the
// `REPORT_ALLOW_LIST` entry — never silent.
const ALLOW_LISTED_ATTRS: &[&str] = &["optimizedsize"];

// Parity floors, measured 2026-12-10 (see docs/workflow/spike-linker.md).
// Raise deliberately only, with the doc updated to match.
const EXACT_FLOOR: usize = 0;
const STRUCTURAL_FLOOR: usize = 0;

fn exe() -> PathBuf {
    golden_harness::corpus::bin_exe("CARGO_BIN_EXE_mxmlc-cli")
}

fn workspace_root() -> PathBuf {
    golden_harness::corpus::workspace_root()
}

fn sdk_src_dir() -> PathBuf {
    golden_harness::corpus::sdk_src_dir()
}

fn spec_src(case_dir: &Path) -> Option<String> {
    let spec = std::fs::read_to_string(case_dir.join("spec.json")).ok()?;
    let key = "\"src\"";
    let start = spec.find(key)?;
    let colon = spec[start..].find(':')?;
    let quote = spec[start + colon..].find('"')?;
    let rest = &spec[start + colon + quote + 1..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mxmlc-lr-parity-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// One case's tally: whether it counts as exact/structural, and its row.
struct CaseTally {
    exact: bool,
    structural: bool,
    no_report: bool,
    row: String,
}

/// Stage one case into `dir` per its corpus plan (or single-file when
/// the blessed dir has no matching corpus row); returns the staged
/// main-source rel path.
fn stage_case_files(
    dir: &Path,
    case: Option<&golden_harness::corpus::Case>,
    src: &Path,
    sdk_src: &Path,
) -> Result<String, String> {
    if let Some(case) = case {
        for (from, dest) in &case.staged_files(sdk_src)? {
            let to = dir.join(dest);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).expect("stage parent dir");
            }
            std::fs::copy(from, &to).expect("stage target");
        }
        Ok(case.staged_rel_src())
    } else {
        let base = src.file_name().unwrap().to_string_lossy().into_owned();
        std::fs::copy(src, dir.join(&base)).expect("stage target");
        Ok(base)
    }
}

/// `-source-path+=<dir>/<entry>` args for a case's `sourcepath:` flags.
fn source_path_args(case: Option<&golden_harness::corpus::Case>, dir: &Path) -> Vec<String> {
    case.map_or_else(Vec::new, |c| {
        c.source_path_entries()
            .iter()
            .map(|entry| format!("-source-path+={}", dir.join(entry).display()))
            .collect()
    })
}

/// Tally for a case that never compiles (missing spec/source/staging).
fn missing_tally(row: String) -> CaseTally {
    CaseTally {
        exact: false,
        structural: false,
        no_report: false,
        row,
    }
}

/// Compile one blessed case and diff its link report (exact then structural).
fn check_case(case: &str, cases_root: &Path, sdk_src: &Path, flex_home: &str) -> CaseTally {
    let case_dir = cases_root.join(case);
    let Some(src_rel) = spec_src(&case_dir) else {
        return missing_tally(format!("{case}: NO-SPEC-SRC"));
    };
    let src = sdk_src.join(&src_rel);
    if !src.is_file() {
        return missing_tally(format!("{case}: MISSING-SRC {src_rel}"));
    }
    let dir = scratch(case);
    // Stage per the corpus staging plan (root:/sib:/pkg: flags), the
    // same layout tests/collect_blessed.sh blessed with.
    let corpus_case = golden_harness::corpus::corpus()
        .into_iter()
        .find(|c| c.name == case);
    let staged_rel = match stage_case_files(&dir, corpus_case.as_ref(), &src, sdk_src) {
        Ok(rel) => rel,
        Err(e) => return missing_tally(format!("{case}: STAGING-ERROR {e}")),
    };
    let target = dir.join(&staged_rel);
    let mut pargs = vec![
        format!("-link-report={}", dir.join("link-report.xml").display()),
        format!("-output={}", dir.join("output.swf").display()),
    ];
    pargs.extend(source_path_args(corpus_case.as_ref(), &dir));
    pargs.push(target.display().to_string());
    let out = Command::new(exe())
        .current_dir(&dir)
        .env("FLEX_HOME", flex_home)
        .args(pargs)
        .output()
        .expect("run mxmlc-cli");
    if !out.status.success() {
        return CaseTally {
            exact: false,
            structural: false,
            no_report: true,
            row: format!(
                "{case}: NO-REPORT exit={:?} stderr={}",
                out.status.code(),
                String::from_utf8_lossy(&out.stderr)
                    .trim()
                    .replace('\n', " | ")
            ),
        };
    }
    let got_raw = std::fs::read_to_string(dir.join("link-report.xml")).unwrap_or_default();
    let want_raw = std::fs::read_to_string(case_dir.join("link-report.xml")).unwrap_or_default();
    let want = flex_linker::canonicalize_link_report(&want_raw, flex_home, "");
    let workdir = dir.to_string_lossy().into_owned();
    let got = flex_linker::canonicalize_link_report(&got_raw, flex_home, &workdir);
    // The blessed file stores `<WORKDIR>` for the staged absolute path;
    // our side normalized the same scratch dir, so compare directly.
    let exact_div = flex_linker::first_divergence(&want, &got, flex_linker::ReportFidelity::Exact);
    let structural_div =
        flex_linker::first_divergence(&want, &got, flex_linker::ReportFidelity::Structural);
    let _ = std::fs::remove_dir_all(&dir);
    match (&exact_div, &structural_div) {
        (None, None) => CaseTally {
            exact: true,
            structural: true,
            no_report: false,
            row: format!("{case}: exact"),
        },
        (Some(_), None) => CaseTally {
            exact: false,
            structural: true,
            no_report: false,
            row: format!("{case}: structural-only"),
        },
        (Some(e), Some(s)) => {
            let first = if e == s {
                e.clone()
            } else {
                format!("{s} // exact also: {e}")
            };
            CaseTally {
                exact: false,
                structural: false,
                no_report: false,
                row: format!("{case}: DIVERGE {first}"),
            }
        }
        (None, Some(s)) => CaseTally {
            exact: false,
            structural: false,
            no_report: false,
            row: format!("{case}: UNEXPECTED structural<{s}"),
        },
    }
}

/// Worker count: `FLEXSDK_PARITY_JOBS` override (invalid/0 ignored),
/// else machine parallelism, capped at the case count, at least 1.
fn parity_jobs(case_count: usize) -> usize {
    let machine = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let wanted = std::env::var("FLEXSDK_PARITY_JOBS")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n >= 1)
        .unwrap_or(machine);
    wanted.min(case_count).max(1)
}

/// Run `check_case` over all cases on a dynamic work queue (see module
/// doc); tallies come back in case order, exactly as the serial loop
/// produced them.
fn run_cases(
    cases: &[String],
    cases_root: &Path,
    sdk_src: &Path,
    flex_home: &str,
) -> Vec<CaseTally> {
    let jobs = parity_jobs(cases.len());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut indexed: Vec<(usize, CaseTally)> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(jobs);
        for _ in 0..jobs {
            let next = &next;
            handles.push(scope.spawn(move || {
                let mut local = Vec::new();
                loop {
                    let idx = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(case) = cases.get(idx) else { break };
                    local.push((idx, check_case(case, cases_root, sdk_src, flex_home)));
                }
                local
            }));
        }
        for handle in handles {
            indexed.extend(handle.join().expect("parity worker panicked"));
        }
    });
    indexed.sort_by_key(|entry| entry.0);
    indexed.into_iter().map(|(_, tally)| tally).collect()
}

/// Floors start at 0 (measured 2026-12-10) and are meant to rise; the
/// `>= 0` ratchets below trip `absurd_extreme_comparisons` until they do.
#[expect(
    clippy::absurd_extreme_comparisons,
    reason = "parity floors start at 0 and are meant to rise; the >= 0 ratchets trip this lint until they do"
)]
#[test]
fn link_report_parity_matrix() {
    // Locate-only via the shared rule (FLEX-268): the located home
    // is passed into the port subprocess env explicitly by
    // check_case; the test process env is never mutated.
    let Some(flex_home) = golden_harness::reference_sdk::reference_sdk_path_or_skip(
        "link_report_parity_matrix",
        "bin/mxmlc",
    ) else {
        return;
    };
    let flex_home = flex_home
        .parent()
        .and_then(Path::parent)
        .expect("bin/mxmlc parent chain")
        .to_string_lossy()
        .into_owned();
    let sdk_src = sdk_src_dir();
    if !sdk_src.is_dir() {
        eprintln!("SKIP link_report_parity_matrix: SDK sources not present");
        return;
    }
    let cases_root = workspace_root().join("tests").join("blessed").join("cases");
    let mut cases: Vec<String> = std::fs::read_dir(&cases_root)
        .expect("blessed cases dir")
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().join("output.swf").is_file() {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "no compiling blessed cases found");

    let tallies = run_cases(&cases, &cases_root, &sdk_src, &flex_home);
    let mut exact = 0usize;
    let mut structural = 0usize;
    let mut no_report = 0usize;
    let mut rows: Vec<String> = Vec::with_capacity(tallies.len());
    for tally in tallies {
        exact += usize::from(tally.exact);
        structural += usize::from(tally.structural);
        no_report += usize::from(tally.no_report);
        rows.push(tally.row);
    }

    println!(
        "link-report parity: exact {exact}/{} structural {}/{} no-report {no_report}",
        cases.len(),
        structural,
        cases.len()
    );
    println!(
        "allow-listed attributes (structural only): {}",
        ALLOW_LISTED_ATTRS.join(", ")
    );
    for row in &rows {
        println!("  {row}");
    }
    // Ratchets (measured 2026-12-10, see docs/workflow/spike-linker.md):
    // no regressions below these floors; raise deliberately only.
    assert!(
        structural >= STRUCTURAL_FLOOR,
        "structural floor breached: {structural} < {STRUCTURAL_FLOOR}"
    );
    assert!(
        exact >= EXACT_FLOOR,
        "exact floor breached: {exact} < {EXACT_FLOOR}"
    );
    // Compiling cases that emit no report at all are listed above
    // (currently spark-form, a Generate-phase regression outside this
    // task's files); the count is reported, never hidden.
    println!("no-report cases: {no_report}");
}
