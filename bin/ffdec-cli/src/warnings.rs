// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sloppy-ABC warning reporting for the CLI
//! verbs: the scan itself lives in
//! `ffdec_lib::flash::abc::sloppy_warnings`;
//! this module derives aggregate counts and
//! emits either the one-line stderr summary
//! (default) or one stderr line per warning
//! (`--verbose`). Warnings never change exit
//! codes or outputs.

use std::collections::BTreeMap;

use ffdec_lib::flash::abc::sloppy_warnings::{SloppyWarning, scan_abc_blocks};
use ffdec_lib::flash::swf::Swf;

use crate::check::collect_abc_blocks;

/// All sloppy warnings of a parsed SWF.
#[must_use]
pub fn warnings_for_swf(swf: &Swf) -> Vec<SloppyWarning> {
    let blocks: Vec<Vec<u8>> = collect_abc_blocks(swf)
        .into_iter()
        .map(|block| block.bytes)
        .collect();
    scan_abc_blocks(&blocks)
}

/// Kind -> count over a warning slice (sorted
/// by kind string for stable reports).
#[must_use]
pub fn warning_counts(warnings: &[SloppyWarning]) -> BTreeMap<String, usize> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    for warning in warnings {
        *out.entry(warning.kind.as_str().to_string()).or_insert(0) += 1;
    }
    out
}

/// Emits warnings to stderr: one line per
/// warning when `verbose`, else a single
/// aggregate summary line iff any are present.
pub fn emit_warnings(warnings: &[SloppyWarning], verbose: bool, stderr: &mut dyn std::fmt::Write) {
    if verbose {
        for warning in warnings {
            let _ = writeln!(stderr, "{}", warning.format_line());
        }
    } else if !warnings.is_empty() {
        let counts = warning_counts(warnings);
        let detail = counts
            .iter()
            .map(|(kind, count)| format!("{kind}={count}"))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            stderr,
            "warning: {} sloppy-ABC warning(s) ({detail})",
            warnings.len()
        );
    }
}
