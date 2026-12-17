//! Parity outcomes: the per-case result record and its constructors.
//!
//! Statuses are `match` (fingerprints agree), `diverge` (first difference
//! recorded in `kind`/`detail`), `crash` (spawn failure or signal death) and
//! `timeout` (per-case wall-clock exceeded).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use super::areas::CaseInput;
use super::norm::{first_diff, squash_detail};

/// Outcome of one case.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub id: String,
    pub area: String,
    pub status: &'static str,
    pub kind: Option<String>,
    pub detail: String,
    /// First semantic SWF divergence (`tag[i] code=… field=… …`),
    /// exact (unsquashed) counterpart of the detail enrichment;
    /// empty when the outcome is not an SWF divergence. Purely
    /// additive in the JSONL schema (see `main.rs`).
    pub swf_divergence: String,
    /// First differing canonical link-report line (blessed vs live),
    /// exact (unsquashed); empty unless the outcome is a link-report
    /// divergence measured with FABRICATED_REF_DIFF=1. Purely additive
    /// in the JSONL schema (see `main.rs`).
    pub link_divergence: String,
}

/// Build a `diverge` outcome for a stdout/stderr text difference:
/// `diagnostics-presence` when one side is empty, else `diagnostics-text`,
/// with the first differing line as detail.
#[must_use]
pub fn text_outcome(case: &CaseInput, stream: &str, want: &str, live: &str) -> Outcome {
    let kind = if want.trim().is_empty() || live.trim().is_empty() {
        "diagnostics-presence"
    } else {
        "diagnostics-text"
    };
    let detail = match first_diff(want, live) {
        Some((lineno, want_line, live_line)) => format!(
            "{stream} line {lineno}: blessed {want:?} live {live:?}",
            want = clip(&want_line),
            live = clip(&live_line)
        ),
        None => format!("{stream}: length differs"),
    };
    Outcome {
        id: case.id.clone(),
        area: case.area.to_string(),
        status: "diverge",
        kind: Some(kind.to_string()),
        detail: squash_detail(&detail),
        swf_divergence: String::new(),
        link_divergence: String::new(),
    }
}

#[must_use]
pub fn clip(text: &str) -> String {
    const LIMIT: usize = 160;
    if text.len() > LIMIT {
        format!("{}…", &text[..text.floor_char_boundary(LIMIT)])
    } else {
        text.to_string()
    }
}

/// Shorten a digest for human-readable details.
#[must_use]
pub fn short(sha: &str) -> String {
    sha.chars().take(12).collect()
}

/// Detail for a port crash: exit code plus the last stderr line (usually
/// the Rust panic location), normalized for clustering.
#[must_use]
pub fn crash_detail(code: i32, raw_err: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(raw_err);
    let last = stderr
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .unwrap_or("no stderr");
    squash_detail(&format!("exit {code}: {last}"))
}
