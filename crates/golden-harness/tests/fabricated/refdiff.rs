//! Link-report comparison for the fabricated parity harness.
//!
//! The verdict is the canonical digest comparison. With
//! `FABRICATED_REF_DIFF=1`, a digest mismatch additionally runs the
//! reference `mxmlc` on the same staged sources and records the first
//! differing canonical line in the outcome's `link_divergence` field, so
//! divergences can be clustered by their first meaningful difference
//! (element/attribute) instead of by the opaque `link-report` kind alone.
//! Fingerprints store only the blessed digest, never the blessed text, so
//! the two-sided diff exists only in this opt-in mode; default verdicts
//! are identical to the digest-only comparison this replaced.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::Path;

use super::areas::CaseInput;
use super::exec::run_with_timeout;
use super::link::{SizeMode, canon_link};
use super::outcome::{Outcome, clip, short};
use super::runner::Ctx;
use super::stage::{build_argv, link_path, stage};

/// Compare the normalized link-report digest.
pub fn compare_link(case: &CaseInput, argv: &[String], work: &Path, ctx: &Ctx) -> Option<Outcome> {
    let rejected = |detail: &str, link_divergence: String| {
        Some(Outcome {
            id: case.id.clone(),
            area: case.area.to_string(),
            status: "diverge",
            kind: Some("link-report".to_string()),
            detail: detail.to_string(),
            swf_divergence: String::new(),
            link_divergence,
        })
    };
    let work_str = work.to_string_lossy();
    let mode = if case.debug_sizes_on_volatile && case.swf_volatile {
        SizeMode::Debug
    } else {
        case.size_mode
    };
    let live_canon = link_path(argv, work)
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|text| canon_link(&text, &work_str, &ctx.flex_home, &ctx.workspace, mode));
    let live_link = live_canon
        .as_ref()
        .map(|canon| golden_harness::sha256::sha256_hex(canon.as_bytes()));
    match (&case.link_sha, live_link.as_deref()) {
        (None, None) => None,
        (None, Some(_)) => rejected("unexpected link-report", String::new()),
        (Some(_), None) => rejected("link-report missing, blessed has one", String::new()),
        (Some(want), Some(got)) => {
            if got == want.as_str() {
                None
            } else {
                let divergence = if ref_diff_enabled() {
                    reference_diff(case, ctx, mode, live_canon.as_deref())
                } else {
                    String::new()
                };
                rejected(
                    &format!("link sha: blessed {}, live {}", short(want), short(got)),
                    divergence,
                )
            }
        }
    }
}

fn ref_diff_enabled() -> bool {
    std::env::var("FABRICATED_REF_DIFF").as_deref() == Ok("1")
}

/// First differing canonical line between a fresh reference run and the
/// live report, or a `ref-diff unavailable` note when either side is
/// missing. Verdicts never depend on this text.
fn reference_diff(case: &CaseInput, ctx: &Ctx, mode: SizeMode, live: Option<&str>) -> String {
    let Some(live) = live else {
        return "ref-diff unavailable: no live link report".to_string();
    };
    let Some(blessed) = reference_canon(case, ctx, mode) else {
        return "ref-diff unavailable: reference run failed".to_string();
    };
    first_line_diff(&blessed, live)
}

/// Canonical link report of a reference `mxmlc` run on the case sources,
/// staged into a `-ref` sibling of the live workdir.
fn reference_canon(case: &CaseInput, ctx: &Ctx, mode: SizeMode) -> Option<String> {
    let binary = Path::new(&ctx.flex_home).join("bin").join("mxmlc");
    if !binary.is_file() {
        return None;
    }
    let refwork = ctx.work_root.join(format!("{}-{}-ref", case.area, case.id));
    stage(case, &refwork).ok()?;
    let argv = build_argv(case, &refwork);
    let (code, _out, _err, timed_out) =
        run_with_timeout(&binary, &argv, &refwork, &ctx.flex_home, ctx.timeout);
    if timed_out || code.is_none() {
        return None;
    }
    let text = std::fs::read_to_string(link_path(&argv, &refwork)?).ok()?;
    let refwork_str = refwork.to_string_lossy();
    Some(canon_link(
        &text,
        &refwork_str,
        &ctx.flex_home,
        &ctx.workspace,
        mode,
    ))
}

fn first_line_diff(want: &str, got: &str) -> String {
    let want_lines: Vec<&str> = want.lines().collect();
    let got_lines: Vec<&str> = got.lines().collect();
    let common = want_lines.len().min(got_lines.len());
    for i in 0..common {
        if want_lines[i] != got_lines[i] {
            return format!(
                "line {}: blessed {:?} live {:?}",
                i + 1,
                clip(want_lines[i]),
                clip(got_lines[i])
            );
        }
    }
    if want_lines.len() == got_lines.len() {
        return "canonical texts equal".to_string();
    }
    let extra = if want_lines.len() > got_lines.len() {
        want_lines[common]
    } else {
        got_lines[common]
    };
    format!(
        "line count: blessed {} live {}; first extra {:?}",
        want_lines.len(),
        got_lines.len(),
        clip(extra)
    )
}
