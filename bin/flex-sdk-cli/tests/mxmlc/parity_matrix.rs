//! Blessed-case parity matrices (FLEX-311): every compiling case's
//! output SWF compared tag-by-tag against
//! `tests/blessed/cases/<case>/output.swf` (the former
//! `swf_parity_matrix`), and its `-link-report` diffed against
//! `tests/blessed/cases/<case>/link-report.xml` (the former
//! `link_report_parity_matrix`) — from ONE `mxmlc` compile per
//! case (`golden_harness::parity_compile`), instead of two
//! subprocess compiles of the same 277 cases. Pins, floors, rows
//! and allow-lists below are the two matrices' own, unchanged.
//!
//! SWF buckets: `byte-identical`, `tag-stream-identical`,
//! `allow-listed`, `divergent` (anything else — the pinned
//! inventory gaps; the divergent SET is pinned by name).
//! Link-report fidelities mirror `flex_linker::ReportFidelity`:
//! `Exact` and `Structural` (everything except the documented
//! `optimizedsize` allow-list).
//!
//! Needs the reference SDK (`FLEX_HOME`) and the SDK source checkout
//! (in-tree `apache-flex-sdk-4.16.1-src`, overridable with
//! `FLEX_SDK_SRC`); skips otherwise.
//!
//! Cases run in parallel (dynamic work queue over `std::thread::scope`):
//! indexed results are printed in case order after all workers join,
//! so observable output matches the serial loop. Workers =
//! `FLEXSDK_PARITY_JOBS` (parsed `>= 1`, invalid/0 ignored), else
//! `min(available_parallelism, case count)`. Each case keeps its own
//! scratch dir (case name + pid keys stay distinct within a process)
//! and its own subprocess.

#![expect(clippy::expect_used, reason = "integration test: fail loudly on bugs")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use golden_harness::parity_compile::{CaseTally, check_case};

// SWF parity pins, measured 2026-12-19 on the 277-case compiling
// corpus (docs/workflow/spike-linker.md §12,
// docs/workflow/swf-parity-divergence.md): byte-identical 0/277,
// tag-stream 277/277, allow-listed 276/277, divergent exactly
// DIVERGENT_PIN (fxg-compile-tests ExportAssets random names).
// Update deliberately only, with the doc updated to match — any new
// difference (a fix landing, a regression, a new volatile field)
// trips these on purpose.
const BYTE_PIN: usize = 0;
const TAG_PIN: usize = 277;
const ALLOW_PIN: usize = 276;
const DIVERGENT_PIN: &[&str] = &["fxg-compile-tests"];

// Link-report allow-list: the one tolerated attribute (mirrors
// `flex_linker::REPORT_ALLOW_LIST`; Structural ignores exactly
// this). Any new tolerated attribute needs a doc-note here AND in
// the `REPORT_ALLOW_LIST` entry — never silent.
const ALLOW_LISTED_ATTRS: &[&str] = &["optimizedsize"];

// Link-report parity floors, measured 2026-12-10 (see
// docs/workflow/spike-linker.md). Raise deliberately only, with the
// doc updated to match.
const EXACT_FLOOR: usize = 0;
const STRUCTURAL_FLOOR: usize = 0;

fn workspace_root() -> PathBuf {
    golden_harness::corpus::workspace_root()
}

fn sdk_src_dir() -> PathBuf {
    golden_harness::corpus::sdk_src_dir()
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
/// produced them. The corpus is parsed once and shared by reference.
fn run_cases(
    cases: &[String],
    cases_root: &Path,
    sdk_src: &Path,
    flex_home: &str,
    exe: &Path,
    corpus_by_name: &HashMap<&str, &golden_harness::corpus::Case>,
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
                    let corpus_case = corpus_by_name.get(case.as_str()).copied();
                    local.push((
                        idx,
                        check_case(case, cases_root, sdk_src, flex_home, exe, corpus_case),
                    ));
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

/// Aggregate tallies, print both matrices' sections, then assert
/// the SWF pins and the link-report floors (both matrices' own
/// asserts, unchanged). Floors start at 0 (measured 2026-12-10)
/// and are meant to rise; the `>= 0` ratchets trip
/// `absurd_extreme_comparisons` until they do.
#[expect(
    clippy::absurd_extreme_comparisons,
    reason = "parity floors start at 0 and are meant to rise; the >= 0 ratchets trip this lint until they do"
)]
fn print_and_assert(cases: &[String], tallies: Vec<CaseTally>) {
    let mut byte_identical = 0usize;
    let mut tag_stream = 0usize;
    let mut allow_listed = 0usize;
    let mut divergent_cases: Vec<String> = Vec::new();
    let mut exact = 0usize;
    let mut structural = 0usize;
    let mut no_report = 0usize;
    let mut swf_rows: Vec<String> = Vec::with_capacity(tallies.len());
    let mut link_rows: Vec<String> = Vec::with_capacity(tallies.len());
    for (case, tally) in cases.iter().zip(tallies) {
        byte_identical += usize::from(tally.byte_identical);
        tag_stream += usize::from(tally.tag_stream);
        allow_listed += usize::from(tally.allow_listed);
        if tally.divergent {
            divergent_cases.push(case.clone());
        }
        exact += usize::from(tally.exact);
        structural += usize::from(tally.structural);
        no_report += usize::from(tally.no_report);
        swf_rows.push(tally.swf_row);
        link_rows.push(tally.link_row);
    }
    let divergent = divergent_cases.len();

    println!(
        "swf parity: byte-identical {byte_identical}/{} tag-stream {tag_stream}/{} allow-listed {allow_listed}/{} divergent {divergent}",
        cases.len(),
        cases.len(),
        cases.len()
    );
    println!(
        "allow-list: {}",
        golden_harness::swf_parity::SWF_PARITY_ALLOW_LIST
            .iter()
            .map(|e| format!("{}({}:{})", e.id, e.location, e.field))
            .collect::<Vec<_>>()
            .join(" ")
    );
    for row in &swf_rows {
        println!("  {row}");
    }
    println!(
        "link-report parity: exact {exact}/{} structural {structural}/{} no-report {no_report}",
        cases.len(),
        cases.len()
    );
    println!(
        "allow-listed attributes (structural only): {}",
        ALLOW_LISTED_ATTRS.join(", ")
    );
    for row in &link_rows {
        println!("  {row}");
    }
    // Compiling cases that emit no report at all are listed above
    // (currently spark-form, a Generate-phase regression outside this
    // task's files); the count is reported, never hidden.
    println!("no-report cases: {no_report}");

    // The divergent SET is pinned, not just its size: any case entering
    // or leaving it (a fix landing, a regression, a new volatile field)
    // fails here first, forcing a deliberate pin+doc update.
    let mut divergent_sorted = divergent_cases.clone();
    divergent_sorted.sort();
    let mut pin_sorted: Vec<String> = DIVERGENT_PIN
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    pin_sorted.sort();
    assert_eq!(
        divergent_sorted, pin_sorted,
        "divergent set moved: update DIVERGENT_PIN + docs/workflow/spike-linker.md"
    );
    // Pins fail on ANY count change — update deliberately with the doc.
    assert_eq!(
        byte_identical, BYTE_PIN,
        "byte-identical pin moved: update BYTE_PIN + docs/workflow/spike-linker.md"
    );
    assert_eq!(
        tag_stream, TAG_PIN,
        "tag-stream pin moved: update TAG_PIN + docs/workflow/spike-linker.md"
    );
    assert_eq!(
        allow_listed, ALLOW_PIN,
        "allow-listed pin moved: update ALLOW_PIN + docs/workflow/spike-linker.md"
    );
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
}

#[test]
fn swf_and_link_report_parity_matrix() {
    // Locate-only via the shared rule (FLEX-268): the located home
    // is passed into the port subprocess env explicitly by the
    // compile helper; the test process env is never mutated.
    let Some(flex_home) = golden_harness::reference_sdk::reference_sdk_path_or_skip(
        "swf_and_link_report_parity_matrix",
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
        eprintln!("SKIP swf_and_link_report_parity_matrix: SDK sources not present");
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

    let exe = golden_harness::corpus::bin_exe("CARGO_BIN_EXE_ashworks-compat");
    let corpus = golden_harness::corpus::corpus();
    let corpus_by_name: HashMap<&str, &golden_harness::corpus::Case> =
        corpus.iter().map(|c| (c.name, c)).collect();
    let tallies = run_cases(
        &cases,
        &cases_root,
        &sdk_src,
        &flex_home,
        &exe,
        &corpus_by_name,
    );

    print_and_assert(&cases, tallies);
}
