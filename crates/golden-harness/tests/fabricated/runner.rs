//! Per-case stage/run/compare for the fabricated parity harness.
//!
//! Each case stages its sources into a fresh workdir (like the reference
//! `rebless.sh`: copy everything except the fingerprint files), runs our
//! `mxmlc-cli` with the reference command line, and compares the compact
//! fingerprint: exit code, normalized stdout/stderr, SWF tag-name sequence
//! with per-tag sizes, and the normalized link-report digest.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::areas::CaseInput;
use super::exec::run_with_timeout;
use super::link::{SizeMode, canon_link};
use super::norm::{mask_gen_names, norm_std, sort_diag_blocks, squash_detail};
use super::outcome::{Outcome, crash_detail, short, text_outcome};
use super::stage::{build_argv, dump_path, find_output, link_path, stage};
use super::tags::{TagSeq, parse_tags};

/// Runtime knobs (env-driven, also set by `tests/fabricated/run.sh`).
#[derive(Debug, Clone)]
pub struct Ctx {
    pub binary: PathBuf,
    pub compc_binary: Option<PathBuf>,
    pub flex_home: String,
    pub workspace: String,
    pub work_root: PathBuf,
    pub timeout: Duration,
}

/// Run one case end to end and compare against its fingerprint.
pub fn run_case(case: &CaseInput, ctx: &Ctx) -> Outcome {
    let fail = |status: &'static str, kind: &str, detail: String| Outcome {
        id: case.id.clone(),
        area: case.area.to_string(),
        status,
        kind: Some(kind.to_string()),
        detail,
        swf_divergence: String::new(),
    };
    if case.cmd.first().is_some_and(|t| t == "compc") {
        if ctx.compc_binary.is_none() {
            return fail(
                "diverge",
                "unsupported-tool",
                format!(
                    "compc case; port has no compc mode ({} flags)",
                    case.cmd.len() - 1
                ),
            );
        }
        return super::compc::run(case, ctx);
    }
    let work = ctx.work_root.join(format!("{}-{}", case.area, case.id));
    if let Err(e) = stage(case, &work) {
        return fail("crash", "crash", format!("stage: {e}"));
    }
    let argv = build_argv(case, &work);
    let work_str = work.to_string_lossy().into_owned();
    let (code, raw_out, raw_err, timed_out) =
        run_with_timeout(&ctx.binary, &argv, &work, &ctx.flex_home, ctx.timeout);
    if timed_out {
        return fail(
            "timeout",
            "timeout",
            format!("no exit within {}s", ctx.timeout.as_secs()),
        );
    }
    let Some(code) = code else {
        return fail(
            "crash",
            "crash",
            "no exit code (signal or spawn failure)".to_string(),
        );
    };
    // Rust panic (101) or signal death (128+N): the port crashed, it did
    // not merely disagree on diagnostics.
    if code == 101 || code > 125 {
        return fail("crash", "crash", crash_detail(code, &raw_err));
    }
    let stdout = String::from_utf8_lossy(&raw_out).into_owned();
    let stderr = String::from_utf8_lossy(&raw_err).into_owned();
    let flex = &ctx.flex_home;
    let ws = &ctx.workspace;

    // 1. Exit code (reference rule: exit == number of `Error:` lines).
    if i64::from(code) != case.exit {
        return fail(
            "diverge",
            "exit-code",
            format!("exit: blessed {}, live {code}", case.exit),
        );
    }

    // 2. Stdout/stderr after normalization (block-sort both sides; gen-name
    // masking mirrors the generators' `canon_lines`).
    let live_out = sort_diag_blocks(&mask_gen_names(&norm_std(&stdout, &work_str, flex, ws)));
    let live_err = sort_diag_blocks(&mask_gen_names(&norm_std(&stderr, &work_str, flex, ws)));
    let want_out = sort_diag_blocks(&case.stdout_exp);
    let want_err = sort_diag_blocks(&case.stderr_exp);
    if live_out != want_out {
        return text_outcome(case, "stdout", &want_out, &live_out);
    }
    if live_err != want_err {
        return text_outcome(case, "stderr", &want_err, &live_err);
    }

    if let Some(problem) = compare_dump(case, &argv, &work, &work_str, flex, ws) {
        return problem;
    }

    // 4. SWF tag stream.
    let output = find_output(&work, &argv, case.area == "cli-config");
    let live_bytes = output.as_ref().and_then(|p| std::fs::read(p).ok());
    let live_tags = live_bytes
        .as_ref()
        .map(|bytes| parse_tags(bytes, case.table));
    if let Some(problem) = compare_tags(case, live_tags.as_ref(), live_bytes.as_deref()) {
        return problem;
    }

    if let Some(problem) = compare_link(case, &argv, &work, &work_str, flex, ws) {
        return problem;
    }

    Outcome {
        id: case.id.clone(),
        area: case.area.to_string(),
        status: "match",
        kind: None,
        detail: String::new(),
        swf_divergence: String::new(),
    }
}

/// Compare the `-dump-config` digest (cli-config `h16` family).
fn compare_dump(
    case: &CaseInput,
    argv: &[String],
    work: &Path,
    work_str: &str,
    flex: &str,
    ws: &str,
) -> Option<Outcome> {
    let want_dump = case.dump_sha.as_ref()?;
    let rejected = |detail: String| {
        Some(Outcome {
            id: case.id.clone(),
            area: case.area.to_string(),
            status: "diverge",
            kind: Some("dump-config".to_string()),
            detail,
            swf_divergence: String::new(),
        })
    };
    let dump = dump_path(argv, work);
    match dump.and_then(|p| std::fs::read_to_string(p).ok()) {
        None => rejected("dump file missing, blessed has one".to_string()),
        Some(text) => {
            let canon = norm_std(&text, work_str, flex, ws);
            let got = golden_harness::sha256::sha256_hex(canon.as_bytes());
            if got.as_str() == want_dump.as_str() {
                None
            } else {
                rejected(format!(
                    "dump sha: blessed {}, live {got}",
                    short(want_dump)
                ))
            }
        }
    }
}

/// Compare the normalized link-report digest.
fn compare_link(
    case: &CaseInput,
    argv: &[String],
    work: &Path,
    work_str: &str,
    flex: &str,
    ws: &str,
) -> Option<Outcome> {
    let rejected = |detail: &str| {
        Some(Outcome {
            id: case.id.clone(),
            area: case.area.to_string(),
            status: "diverge",
            kind: Some("link-report".to_string()),
            detail: detail.to_string(),
            swf_divergence: String::new(),
        })
    };
    let report = link_path(argv, work);
    let live_link = report
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|text| {
            let mode = if case.debug_sizes_on_volatile && case.swf_volatile {
                SizeMode::Debug
            } else {
                case.size_mode
            };
            golden_harness::sha256::sha256_hex(
                canon_link(&text, work_str, flex, ws, mode).as_bytes(),
            )
        });
    match (&case.link_sha, live_link) {
        (None, None) => None,
        (None, Some(_)) => rejected("unexpected link-report"),
        (Some(_), None) => rejected("link-report missing, blessed has one"),
        (Some(want), Some(got)) => {
            if got.as_str() == want.as_str() {
                None
            } else {
                rejected(&format!(
                    "link sha: blessed {}, live {}",
                    short(want),
                    short(&got)
                ))
            }
        }
    }
}

/// First-divergence text for a fingerprint tag mismatch: the
/// blessed (fingerprint) side plus the live tag at the same index
/// described by `swf-inspect`. Fingerprints store no blessed SWF
/// bytes, so no two-sided semantic diff is possible here — the
/// library path (`compare_case`) runs that where both streams
/// exist. Exact values live here; `detail` gets a squashed copy.
fn live_tag_divergence(live_bytes: Option<&[u8]>, at: usize, fallback: &str) -> String {
    match live_bytes.and_then(|b| golden_harness::swf_diff::describe_live_tag(b, at)) {
        Some(live) => format!("tag[{at}] {fallback}; live {live}"),
        None => format!("tag[{at}] {fallback}"),
    }
}

fn compare_tags(
    case: &CaseInput,
    live: Option<&TagSeq>,
    live_bytes: Option<&[u8]>,
) -> Option<Outcome> {
    let fail = |kind: &str, detail: String, swf_divergence: String| {
        Some(Outcome {
            id: case.id.clone(),
            area: case.area.to_string(),
            status: "diverge",
            kind: Some(kind.to_string()),
            detail: squash_detail(&detail),
            swf_divergence,
        })
    };
    let expected_empty = case.tags.is_empty();
    match (expected_empty, live) {
        (true, None) => None,
        (true, Some(_)) => fail(
            "tag-stream",
            "unexpected SWF output, blessed has none".to_string(),
            String::new(),
        ),
        (false, None) => fail(
            "tag-stream",
            "SWF missing, blessed has one".to_string(),
            format!(
                "tag[0] field=tag_code blessed={} live=<missing>",
                case.tags[0].0
            ),
        ),
        (false, Some(live_seq)) => {
            let expected_kind = case.tags.len() == 1 && case.tags[0].1.is_none();
            match live_seq {
                TagSeq::Kind(kind) => {
                    if expected_kind && case.tags[0].0 == *kind {
                        None
                    } else {
                        fail(
                            "tag-stream",
                            format!("live output kind {kind}, blessed has tags"),
                            String::new(),
                        )
                    }
                }
                TagSeq::Tags(actual) => compare_tag_list(case, actual, expected_kind, live_bytes),
            }
        }
    }
}

/// Tag-name then tag-size comparison for a parsed live tag list
/// (extracted from `compare_tags` to keep that function readable).
fn compare_tag_list(
    case: &CaseInput,
    actual: &[(String, u64)],
    expected_kind: bool,
    live_bytes: Option<&[u8]>,
) -> Option<Outcome> {
    let fail = |kind: &str, detail: String, swf_divergence: String| {
        Some(Outcome {
            id: case.id.clone(),
            area: case.area.to_string(),
            status: "diverge",
            kind: Some(kind.to_string()),
            detail: squash_detail(&detail),
            swf_divergence,
        })
    };
    if expected_kind && is_special(&case.tags[0].0) {
        if case.tags[0].0 == "NotSWF" && actual.len() == 1 && actual[0].0 == "Raw" {
            return None; // cli-config's `NotSWF` names the runner's `Raw` blob.
        }
        return fail(
            "tag-stream",
            format!(
                "live has {} tags, blessed kind {}",
                actual.len(),
                case.tags[0].0
            ),
            live_tag_divergence(
                live_bytes,
                0,
                &format!("field=tag_code blessed={}", case.tags[0].0),
            ),
        );
    }
    let names_only =
        case.names_only || case.swf_volatile || case.tags.iter().all(|(_, s)| s.is_none());
    let want_names: Vec<&str> = case.tags.iter().map(|(n, _)| n.as_str()).collect();
    let got_names: Vec<&str> = actual.iter().map(|(n, _)| n.as_str()).collect();
    if want_names != got_names {
        let at = want_names
            .iter()
            .zip(got_names.iter())
            .position(|(w, g)| w != g)
            .unwrap_or(want_names.len().min(got_names.len()));
        let want_at = want_names.get(at).copied().unwrap_or("∅");
        let got_at = got_names.get(at).copied().unwrap_or("∅");
        let swf_divergence = live_tag_divergence(
            live_bytes,
            at,
            &format!("field=tag_code blessed={want_at} live={got_at}"),
        );
        return fail(
            "tag-stream",
            format!(
                "tags differ at [{at}]: blessed {want_at} live {got_at} ({} vs {} tags); swf-inspect: {swf_divergence}",
                want_names.len(),
                got_names.len()
            ),
            swf_divergence,
        );
    }
    if !names_only {
        let want_sizes: Vec<u64> = case.tags.iter().filter_map(|(_, s)| *s).collect();
        let got_sizes: Vec<u64> = actual.iter().map(|(_, s)| *s).collect();
        if want_sizes != got_sizes {
            let at = want_sizes
                .iter()
                .zip(got_sizes.iter())
                .position(|(w, g)| w != g)
                .unwrap_or(0);
            let name = want_names.get(at).copied().unwrap_or("?");
            let want_size = want_sizes
                .get(at)
                .map_or_else(|| "?".to_owned(), std::string::ToString::to_string);
            let swf_divergence = live_tag_divergence(
                live_bytes,
                at,
                &format!("field=length blessed_size={want_size}"),
            );
            return fail(
                "size",
                format!(
                    "tag sizes differ at [{at}] {name} in [{}]; swf-inspect: {swf_divergence}",
                    join_names(&want_names)
                ),
                swf_divergence,
            );
        }
    }
    None
}

fn is_special(name: &str) -> bool {
    matches!(name, "NotSWF" | "Raw" | "BadZlib" | "ParseError")
}

fn join_names(names: &[&str]) -> String {
    const LIMIT: usize = 8;
    let mut out: Vec<&str> = names.iter().take(LIMIT).copied().collect();
    if names.len() > LIMIT {
        out.push("…");
    }
    out.join(",")
}
