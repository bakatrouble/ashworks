//! Opt-in ABC verification of port-produced SWFs (`VERIFY_ABC=1`).
//!
//! After the parity run, every staged case workdir's emitted SWF is
//! verified with [`golden_harness::verify`]; failures are printed with
//! case id and the exact `VerifyError`, written as JSON lines to
//! `VERIFY_ABC_REPORT` (default `fabricated-verify.jsonl` under
//! the temp dir),
//! and fail the test unless allow-listed in
//! `tests/fabricated/verify-allowlist.tsv` (scope `port`). Port output
//! is expected clean; reference tolerances live under scope `blessed`.

#![expect(clippy::expect_used, reason = "integration test: fail loudly on bugs")]

use std::collections::BTreeMap;
use std::path::Path;

use golden_harness::verify::{Failure, parse_allowlist, unlisted, verify_swf};

use super::areas::CaseInput;
use super::json_escape;
use super::runner::Ctx;
use super::stage::{build_argv, find_output};

fn default_report() -> String {
    std::env::temp_dir()
        .join("fabricated-verify.jsonl")
        .display()
        .to_string()
}

#[must_use]
pub fn enabled() -> bool {
    std::env::var("VERIFY_ABC").as_deref() == Ok("1")
}

/// Parallel collection over staged workdirs:
/// `(cases with SWF, units, bodies, failures)`.
fn collect(cases: &[CaseInput], ctx: &Ctx) -> (usize, usize, usize, Vec<Failure>) {
    let jobs = 8usize;
    let mut failures: Vec<Failure> = Vec::new();
    let mut with_swf = 0usize;
    let mut units = 0usize;
    let mut bodies = 0usize;
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for worker in 0..jobs {
            let mine: Vec<CaseInput> = cases
                .iter()
                .enumerate()
                .filter(|(idx, _)| idx % jobs == worker)
                .map(|(_, c)| (*c).clone())
                .collect();
            let ctx = ctx.clone();
            handles.push(scope.spawn(move || {
                let mut local_failures: Vec<Failure> = Vec::new();
                let mut local_swf = 0usize;
                let mut local_units = 0usize;
                let mut local_bodies = 0usize;
                for case in &mine {
                    let work = ctx.work_root.join(format!("{}-{}", case.area, case.id));
                    let argv = build_argv(case, &work);
                    let Some(out_path) = find_output(&work, &argv, case.area == "cli-config")
                    else {
                        continue;
                    };
                    let Ok(bytes) = std::fs::read(&out_path) else {
                        continue;
                    };
                    let r = verify_swf("port", &case.id, &bytes);
                    local_swf += 1;
                    local_units += r.units;
                    local_bodies += r.bodies;
                    local_failures.extend(r.failures);
                }
                (local_swf, local_units, local_bodies, local_failures)
            }));
        }
        for handle in handles {
            let (s, u, b, f) = handle.join().expect("verify worker panicked");
            with_swf += s;
            units += u;
            bodies += b;
            failures.extend(f);
        }
    });
    failures.sort_by(|a, b| (&a.case, &a.unit, a.body).cmp(&(&b.case, &b.unit, b.body)));
    (with_swf, units, bodies, failures)
}

/// Write the JSONL failure report; returns its path.
fn write_report(failures: &[Failure], bad: &[Failure]) -> String {
    use std::fmt::Write as _;
    let report_path = std::env::var("VERIFY_ABC_REPORT").unwrap_or_else(|_| default_report());
    if let Some(parent) = Path::new(&report_path).parent() {
        std::fs::create_dir_all(parent).expect("create verify report dir");
    }
    let mut report = String::new();
    for f in failures {
        let allowlisted = !bad.iter().any(|b| b.key() == f.key());
        let _ = writeln!(
            report,
            "{{\"case\":\"{}\",\"unit\":\"{}\",\"body\":{},\"kind\":\"{}\",\"allowlisted\":{},\"error\":\"{}\"}}",
            json_escape(&f.case),
            json_escape(&f.unit),
            f.body.map_or_else(|| "null".to_string(), |b| b.to_string()),
            f.kind,
            allowlisted,
            json_escape(&f.message),
        );
    }
    std::fs::write(&report_path, &report).expect("write verify report");
    report_path
}

/// Verify every port-produced SWF left in the staged workdirs.
/// No-op unless `VERIFY_ABC=1`.
pub fn run(root: &Path, cases: &[CaseInput], ctx: &Ctx) {
    if !enabled() {
        return;
    }
    let (with_swf, units, bodies, failures) = collect(cases, ctx);

    let allow_path = root
        .join("tests")
        .join("fabricated")
        .join("verify-allowlist.tsv");
    let allow_text = std::fs::read_to_string(&allow_path).unwrap_or_default();
    let entries = parse_allowlist(&allow_text);
    let port_entries: Vec<_> = entries
        .iter()
        .filter(|e| e.scope == "port")
        .cloned()
        .collect();
    let bad = unlisted(&failures, &port_entries);

    let mut by_kind: BTreeMap<&str, usize> = BTreeMap::new();
    for f in &failures {
        *by_kind.entry(f.kind).or_insert(0) += 1;
    }
    println!(
        "verify[port]: {} cases with SWF ({} selected), {} units, {} bodies, {} failures {:?}",
        with_swf,
        cases.len(),
        units,
        bodies,
        failures.len(),
        by_kind
    );
    let report_path = write_report(&failures, &bad);
    println!("verify[port]: report {report_path}");

    let stale = golden_harness::verify::stale(&port_entries, &failures);
    for e in &stale {
        eprintln!(
            "verify[port]: stale allow-list entry {} {} body {:?} {}",
            e.case, e.unit, e.body, e.kind
        );
    }
    assert!(
        bad.is_empty(),
        "VERIFY_ABC=1: {} new port verify failures ({} allow-listed):\n{}",
        bad.len(),
        failures.len() - bad.len(),
        bad.iter()
            .take(30)
            .map(|f| format!(
                "{}!{} body {:?} {}: {}",
                f.case, f.unit, f.body, f.kind, f.message
            ))
            .collect::<Vec<_>>()
            .join("\n")
    );
}
