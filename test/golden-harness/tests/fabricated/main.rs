//! Fabricated-corpus parity: run the port against every fabricated case.
//!
//! For each case in every area index (`tests/fabricated/<area>/cases.tsv`,
//! with cli-config and mxml keeping theirs at `cases/cases.tsv`), this test
//! stages the case sources, runs our `mxmlc-cli` with the reference command
//! line, and compares the compact fingerprint (exit code, normalized
//! stdout/stderr, SWF tag-name sequence with per-tag sizes, normalized
//! link-report digest) against the reference `fingerprint.json` /
//! `expect.json`.
//!
//! The test itself never fails on divergence: it writes a machine-readable
//! report (JSON lines: `id`, `area`, `status`, `kind`, `detail`, plus the
//! additive `swf_divergence` field — empty unless the outcome is an SWF
//! tag-stream/size divergence, where it carries the exact first-divergence
//! text from `swf-inspect` — and `elapsed_ms`, the per-case wall-clock
//! cost in milliseconds; report consumers ignore unknown fields) to
//! `/tmp/opencode/fabricated-report.jsonl` and prints a per-area summary.
//! Set `FABRICATED_STRICT=1` to fail on divergences (CI); ids listed in
//! `tests/fabricated/known-divergences.tsv` (`id\treason`) are subtracted
//! before the strict gate.
//!
//! Knobs: `FABRICATED_JOBS` (default 8), `FABRICATED_TIMEOUT_SECS`
//! (default 120), `FABRICATED_FILTER` (comma-separated area names or id
//! substrings), `FABRICATED_REPORT` (report path override), `MXMLC_CLI`
//! (binary path override), `FLEX_HOME` (reference SDK root).
//! `FABRICATED_REF_DIFF=1` additionally records the first differing
//! canonical link-report line (against a reference run) in the additive
//! `link_divergence` report field; verdicts are unchanged.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod abc_cmp;
mod areas;
mod catalog_canon;
mod compc;
mod compc_tests;
mod diag_shape;
mod exec;
mod font3_mask;
mod json;
mod link;
mod mask_fallback;
mod metadata_mask;
mod norm;
mod outcome;
mod phaseout_fallback;
mod refdiff;
mod runner;
mod sprite3_mask;
mod stage;
mod tags;
mod verify;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use areas::{AREAS, CaseInput, load_area, workspace_root};
use outcome::Outcome;
use runner::{Ctx, run_case};

const DEFAULT_REPORT: &str = "/tmp/opencode/fabricated-report.jsonl";

/// Resolve the port binary: `MXMLC_CLI`, else the workspace release build,
/// else the debug build.
/// Candidate target dirs, `CARGO_TARGET_DIR` first (candidate worktrees
/// share the main checkout's target dir), then the workspace-local one.
fn target_dirs(root: &std::path::Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(dir) = std::env::var("CARGO_TARGET_DIR") {
        dirs.push(PathBuf::from(dir));
    }
    dirs.push(root.join("target"));
    dirs
}

fn find_binary(root: &std::path::Path) -> PathBuf {
    if let Ok(path) = std::env::var("MXMLC_CLI") {
        let cand = PathBuf::from(&path);
        assert!(cand.is_file(), "MXMLC_CLI={path} is not a file");
        return cand;
    }
    for dir in target_dirs(root) {
        for profile in ["release", "debug"] {
            let cand = dir.join(profile).join("mxmlc-cli");
            if cand.is_file() {
                return cand;
            }
        }
    }
    panic!(
        "mxmlc-cli binary not found (run tests/fabricated/run.sh to build it, \
         or set MXMLC_CLI)"
    );
}

/// Resolve the compc port binary: `COMPC_CLI`, else `compc-cli` next to
/// the mxmlc binary. Absent is allowed until the compc mode exists.
fn find_compc_binary(root: &std::path::Path) -> Option<PathBuf> {
    if let Ok(path) = std::env::var("COMPC_CLI") {
        let cand = PathBuf::from(&path);
        assert!(cand.is_file(), "COMPC_CLI={path} is not a file");
        return Some(cand);
    }
    for dir in target_dirs(root) {
        for profile in ["release", "debug"] {
            let cand = dir.join(profile).join("compc-cli");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// The pre-coverage golden case ids (`tests/fabricated/old-goldens.tsv`).
/// When `FABRICATED_OLD_GOLDENS=1` (opt-in `run.sh --old-goldens`),
/// runs select only these cases; the default is the full corpus.
fn old_golden_ids(root: &std::path::Path) -> BTreeSet<String> {
    let path = root
        .join("tests")
        .join("fabricated")
        .join("old-goldens.tsv");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!("read {}: {e}", path.display());
    });
    text.lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect()
}

fn selected(mut cases: Vec<CaseInput>, root: &std::path::Path) -> Vec<CaseInput> {
    if std::env::var("FABRICATED_OLD_GOLDENS").as_deref() == Ok("1") {
        let ids = old_golden_ids(root);
        cases.retain(|c| ids.contains(&c.id));
    }
    let Ok(filter) = std::env::var("FABRICATED_FILTER") else {
        return cases;
    };
    let wants: Vec<String> = filter
        .split(',')
        .map(str::trim)
        .map(str::to_lowercase)
        .collect();
    cases
        .into_iter()
        .filter(|c| {
            wants
                .iter()
                .any(|w| c.area.contains(w.as_str()) || c.id.to_lowercase().contains(w.as_str()))
        })
        .collect()
}

/// Load `tests/fabricated/known-divergences.tsv` (`id\treason`, `#`
/// comments and blank lines ignored).
fn load_allow_list(root: &std::path::Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let path = root
        .join("tests")
        .join("fabricated")
        .join("known-divergences.tsv");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return map;
    };
    for line in text.lines().skip(1) {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (id, reason) = line.split_once('\t').unwrap_or((line, ""));
        map.insert(id.trim().to_string(), reason.trim().to_string());
    }
    map
}

fn json_escape(text: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(text.len() + 2);
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

#[test]
fn fabricated_parity() {
    let root = workspace_root();
    let binary = find_binary(&root);
    let compc_binary = find_compc_binary(&root);
    // Locate-only via the shared rule (FLEX-268): `$FLEX_HOME`, else
    // `$HOME/Applications/...`. The located home is passed into port
    // subprocess env explicitly by the runner (`exec.rs`); the test
    // process env is never mutated. Absent SDK keeps the standard
    // path as the normalize root but logs the canonical skip.
    let flex_home = match golden_harness::reference_sdk::reference_sdk_home() {
        Some(home) => home.to_string_lossy().into_owned(),
        None => {
            golden_harness::reference_sdk::log_reference_skip("fabricated_parity");
            let home = std::env::var_os("HOME").unwrap_or_default();
            PathBuf::from(home)
                .join("Applications")
                .join(golden_harness::reference_sdk::REFERENCE_SDK_DIRNAME)
                .to_string_lossy()
                .into_owned()
        }
    };
    let ctx = Ctx {
        binary,
        compc_binary,
        flex_home,
        workspace: root.to_string_lossy().into_owned(),
        // Per-process work root: concurrent harness runs (master gates plus
        // lane worktrees) stage cases into per-case dirs under this root and
        // `stage` recreates them with remove_dir_all, so a shared fixed root
        // makes parallel runs delete each other's inputs mid-compile.
        work_root: std::env::var_os("FABRICATED_WORK_ROOT").map_or_else(
            || {
                PathBuf::from(format!(
                    "/tmp/opencode/fabricated-work-{}",
                    std::process::id()
                ))
            },
            PathBuf::from,
        ),
        timeout: Duration::from_secs(env_usize("FABRICATED_TIMEOUT_SECS", 120) as u64),
    };
    let jobs = env_usize("FABRICATED_JOBS", 8).max(1);

    let mut cases: Vec<CaseInput> = Vec::new();
    for area in &AREAS {
        cases.extend(load_area(&root, area));
    }
    let cases = selected(cases, &root);
    assert!(!cases.is_empty(), "no fabricated cases selected");

    // Dynamic work queue: workers pull case indices from a shared atomic
    // counter, so a fast worker steals remaining cases instead of idling
    // behind a straggler shard (per-case costs vary widely). Outcomes are
    // sorted by (area, id) below, so completion order never reaches the
    // report.
    let next = AtomicUsize::new(0);
    let mut timed: Vec<TimedOutcome> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 0..jobs {
            let ctx = &ctx;
            let cases = &cases;
            let next = &next;
            handles.push(scope.spawn(move || {
                let mut local = Vec::new();
                loop {
                    let idx = next.fetch_add(1, Ordering::Relaxed);
                    let Some(case) = cases.get(idx) else { break };
                    let started = std::time::Instant::now();
                    let outcome = run_case(case, ctx);
                    local.push(TimedOutcome {
                        outcome,
                        elapsed_ms: u64::try_from(started.elapsed().as_millis())
                            .unwrap_or(u64::MAX),
                    });
                }
                local
            }));
        }
        for handle in handles {
            timed.extend(handle.join().expect("parity worker panicked"));
        }
    });
    timed.sort_by(|a, b| (&a.outcome.area, &a.outcome.id).cmp(&(&b.outcome.area, &b.outcome.id)));

    let report_path =
        std::env::var("FABRICATED_REPORT").unwrap_or_else(|_| DEFAULT_REPORT.to_string());
    if let Some(parent) = PathBuf::from(&report_path).parent() {
        std::fs::create_dir_all(parent).expect("create report dir");
    }
    let mut report = String::new();
    for entry in &timed {
        write_report_line(&mut report, &entry.outcome, entry.elapsed_ms);
    }
    std::fs::write(&report_path, &report).expect("write fabricated report");

    let outcomes: Vec<Outcome> = timed.into_iter().map(|entry| entry.outcome).collect();
    print_summary(&outcomes, &report_path);
    enforce_strict(&outcomes, &root);
    // Opt-in (VERIFY_ABC=1): verify every port-produced SWF still in
    // the staged workdirs; no-op (zero added runtime) otherwise.
    verify::run(&root, &cases, &ctx);
}

/// One case outcome plus its wall-clock cost (integer milliseconds).
struct TimedOutcome {
    outcome: Outcome,
    elapsed_ms: u64,
}

/// Append one JSONL report line for an outcome.
fn write_report_line(report: &mut String, outcome: &Outcome, elapsed_ms: u64) {
    use std::fmt::Write as _;
    let kind = outcome.kind.as_deref().unwrap_or("");
    let _ = writeln!(
        report,
        "{{\"id\":\"{}\",\"area\":\"{}\",\"status\":\"{}\",\"kind\":\"{}\",\"detail\":\"{}\",\"swf_divergence\":\"{}\",\"link_divergence\":\"{}\",\"elapsed_ms\":{}}}",
        json_escape(&outcome.id),
        json_escape(&outcome.area),
        outcome.status,
        json_escape(kind),
        json_escape(&outcome.detail),
        json_escape(&outcome.swf_divergence),
        json_escape(&outcome.link_divergence),
        elapsed_ms,
    );
}

/// Print the per-area pass rates plus divergence-kind counts.
fn print_summary(outcomes: &[Outcome], report_path: &str) {
    let mut area_total: BTreeMap<&str, usize> = BTreeMap::new();
    let mut area_match: BTreeMap<&str, usize> = BTreeMap::new();
    let mut kind_count: BTreeMap<&str, usize> = BTreeMap::new();
    for outcome in outcomes {
        *area_total.entry(outcome.area.as_str()).or_insert(0) += 1;
        if outcome.status == "match" {
            *area_match.entry(outcome.area.as_str()).or_insert(0) += 1;
        }
        *kind_count
            .entry(outcome.kind.as_deref().unwrap_or("-"))
            .or_insert(0) += 1;
    }
    for area in area_total.keys() {
        let total = area_total[area];
        let matched = area_match.get(area).copied().unwrap_or(0);
        let tenths = 1000 * matched / total;
        println!(
            "fabricated[{area}]: {matched}/{total} match ({}.{}%)",
            tenths / 10,
            tenths % 10
        );
    }
    println!("fabricated[kinds]: {kind_count:?}");
    println!(
        "fabricated[report]: {report_path} ({} cases)",
        outcomes.len()
    );
}

/// Fail the test on divergences not covered by the allow-list, when
/// `FABRICATED_STRICT=1` (CI gate).
fn enforce_strict(outcomes: &[Outcome], root: &std::path::Path) {
    if std::env::var("FABRICATED_STRICT").as_deref() != Ok("1") {
        return;
    }
    let allowed = load_allow_list(root);
    let mut unlisted: BTreeSet<String> = BTreeSet::new();
    for outcome in outcomes {
        if outcome.status != "match" && !allowed.contains_key(&outcome.id) {
            unlisted.insert(format!(
                "{} {} {} {}",
                outcome.area,
                outcome.id,
                outcome.kind.as_deref().unwrap_or("?"),
                outcome.detail
            ));
        }
    }
    assert!(
        unlisted.is_empty(),
        "FABRICATED_STRICT=1: {} unlisted divergences ({} allow-listed):\n{}",
        unlisted.len(),
        allowed.len(),
        unlisted
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
