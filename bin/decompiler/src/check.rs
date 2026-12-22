// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ffdec check`: decompile-only validation. The SWF is
//! parsed with the `ffdec-lib` container, every `DoABC`
//! block is collected, and the export-reachable method
//! bodies are decompiled through the parallel batch
//! seam (`decompile_abc_reachable_bodies_parallel`):
//! Java's AS3 exporter converts only bodies reachable
//! from a script root, so orphan bodies are never
//! attempted here either. Every AVM1 body is
//! collected too (`check_avm1`) and decompiled
//! through the AS2 seam. This is the corpus
//! gap-hunt verb: `--json` emits exactly one
//! JSON object line per invocation (unreadable
//! files are the exception: stderr, exit 2).
//!
//! Statuses: `ok` (every reachable ABC body
//! decompiled, no AVM1 failure), `no-abc` (no
//! DoABC blocks; AVM1 outcomes ride additive
//! fields), `body-errors` (an ABC body/decode
//! failed), `avm1-body-errors` (no ABC failure,
//! an AVM1 body failed), `parse-error`, `panic`.
//! Exit `0` for `ok`/`no-abc`, `1` otherwise, `2`
//! for usage/I/O failures before the check.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::ExitCode;

use ffdec_lib::flash::abc::types::method_body::reachable::decompile_abc_reachable_bodies_parallel;
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use serde::Serialize;
use std::collections::BTreeMap;

use crate::check_avm1::{
    Avm1Failure, code_kind, collect_avm1_blocks, decompile_avm1_blocks, has_avm2_tag,
};
use crate::{one_line, panic_message};
use ffdec_lib::flash::abc::sloppy_warnings::SloppyWarning;

/// One failed body (or the single synthetic entry for
/// parse/panic/decode failures, which uses body/method 0).
#[derive(Debug, Clone, Serialize)]
pub struct CheckFailure {
    /// Body index within its ABC (batch outcome index).
    pub body: usize,
    /// Owning method index.
    pub method: u32,
    /// Failure message.
    pub error: String,
    /// ABC block index within the file: ordinal
    /// among the file's DoABC/DoABC2 tags in file
    /// order (empty blocks included in the count).
    /// `None` for synthetic parse/panic entries,
    /// which belong to no ABC block.
    pub abc_index: Option<usize>,
    /// ABC tag name (`DoABC` / `DoABC2`) owning
    /// the block, where available.
    pub abc_tag: Option<String>,
}

/// The `--json` object (field order is the emitted order).
#[derive(Debug, Default, Serialize)]
pub struct CheckReport {
    /// Input file, as given on the command line.
    pub file: String,
    /// Input size in bytes.
    pub bytes: usize,
    /// `ok | no-abc | body-errors | parse-error | panic`.
    pub status: String,
    /// Export-reachable bodies attempted across all ABCs.
    pub bodies: usize,
    /// Sloppy-ABC warning count (additive; never
    /// affects status).
    pub warnings: usize,
    /// Sloppy-ABC warnings by kind (additive).
    pub warning_kinds: BTreeMap<String, usize>,
    /// Per-body failures.
    pub failures: Vec<CheckFailure>,
    /// Bodies with a >= 3 dup+binop run (
    /// read-only obfuscation counter; additive,
    /// never affects status).
    pub obf_dupbinop: usize,
    /// Bodies with a junk jump / unreachable run.
    pub obf_junkjump: usize,
    /// Bodies with a constant-fed conditional branch.
    pub obf_constcond: usize,
    /// Bodies matching the simplify-fold proxy
    /// (const, const, arith-binop).
    pub simplify_diff: usize,
    /// Code kind by block presence (`no-code` /
    /// `avm1-only` / `avm2-only` / `both`; `unknown`
    /// for synthetic parse/panic reports).
    pub code_kind: String,
    /// AVM1 blocks carrying at least one body.
    pub avm1_blocks: usize,
    /// AVM1 bodies attempted across all blocks.
    pub avm1_bodies: usize,
    /// Per-body AVM1 failures (additive).
    pub avm1_failures: Vec<Avm1Failure>,
}

impl CheckReport {
    fn synthetic(file: &str, bytes: usize, status: &str, error: String) -> Self {
        Self {
            file: file.to_string(),
            bytes,
            status: status.to_string(),
            failures: vec![CheckFailure {
                body: 0,
                method: 0,
                error,
                abc_index: None,
                abc_tag: None,
            }],
            code_kind: "unknown".to_string(),
            ..Self::default()
        }
    }

    fn exit_code(&self) -> ExitCode {
        match self.status.as_str() {
            "ok" | "no-abc" => ExitCode::SUCCESS,
            _ => ExitCode::from(1),
        }
    }
}

/// Runs `ffdec check`.
pub fn run_check(
    swf_path: &Path,
    threads: usize,
    json: bool,
    verbose: bool,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let file = swf_path.display().to_string();
    let data = match std::fs::read(swf_path) {
        Ok(data) => data,
        Err(error) => {
            let _ = writeln!(stderr, "error: cannot read {file}: {error}");
            return ExitCode::from(2);
        }
    };
    let report = match catch_unwind(AssertUnwindSafe(|| check_bytes(&file, &data, threads))) {
        Ok(report) => report,
        Err(payload) => CheckReport::synthetic(
            &file,
            data.len(),
            "panic",
            format!("panic: {}", panic_message(&payload)),
        ),
    };
    let warnings = scan_warnings(&data, threads);
    let obfuscation = scan_obfuscation(&data, threads);
    let mut report = report;
    report.warnings = warnings.len();
    report.warning_kinds = crate::warnings::warning_counts(&warnings);
    report.obf_dupbinop = obfuscation.dupbinop;
    report.obf_junkjump = obfuscation.junkjump;
    report.obf_constcond = obfuscation.constcond;
    report.simplify_diff = obfuscation.simplify_diff;
    if verbose {
        crate::warnings::emit_warnings(&warnings, true, stderr);
    }
    if json {
        let line = serde_json::to_string(&report).unwrap_or_default();
        let _ = writeln!(stdout, "{line}");
    } else {
        let mut summary = format!(
            "check: {} file={} bytes={} bodies={} failures={} warnings={} \
             obf_dupbinop={} obf_junkjump={} obf_constcond={} simplify_diff={} \
             code_kind={} avm1_blocks={} avm1_bodies={} avm1_failures={}",
            report.status,
            report.file,
            report.bytes,
            report.bodies,
            report.failures.len(),
            report.warnings,
            report.obf_dupbinop,
            report.obf_junkjump,
            report.obf_constcond,
            report.simplify_diff,
            report.code_kind,
            report.avm1_blocks,
            report.avm1_bodies,
            report.avm1_failures.len()
        );
        if let Some(first) = report.failures.first() {
            use std::fmt::Write as _;
            if let (Some(abc_index), Some(abc_tag)) = (first.abc_index, first.abc_tag.as_deref()) {
                let _ = write!(
                    summary,
                    " first-error=abc {} ({}) body {} method {}: {}",
                    abc_index,
                    abc_tag,
                    first.body,
                    first.method,
                    one_line(&first.error)
                );
            } else {
                let _ = write!(
                    summary,
                    " first-error=body {} method {}: {}",
                    first.body,
                    first.method,
                    one_line(&first.error)
                );
            }
        } else if let Some(first) = report.avm1_failures.first() {
            use std::fmt::Write as _;
            let _ = write!(
                summary,
                " first-error=avm1 {} ({}) body {}: {}",
                first.block,
                first.tag,
                first.body,
                one_line(&first.error)
            );
        }
        let _ = writeln!(stdout, "{summary}");
    }
    report.exit_code()
}

/// Parse + decompile proper (runs inside the whole-file
/// catch in [`run_check`]).
fn check_bytes(file: &str, data: &[u8], threads: usize) -> CheckReport {
    let swf = match Swf::from_bytes_with_threads(data, threads) {
        Ok(swf) => swf,
        Err(error) => {
            return CheckReport::synthetic(file, data.len(), "parse-error", error.to_string());
        }
    };
    let blocks = collect_abc_blocks(&swf);
    let avm1_blocks = collect_avm1_blocks(&swf);
    let (avm1_bodies, avm1_failures) = decompile_avm1_blocks(&avm1_blocks, swf.version);
    let kind = code_kind(has_avm2_tag(&swf), !avm1_blocks.is_empty());
    let mut bodies = 0_usize;
    let mut failures: Vec<CheckFailure> = Vec::new();
    for block in &blocks {
        match decompile_abc_reachable_bodies_parallel(&block.bytes, threads) {
            Ok(outcomes) => {
                bodies += outcomes.len();
                for outcome in outcomes {
                    if let Some(error) = outcome.failure {
                        failures.push(CheckFailure {
                            body: outcome.body_index,
                            method: outcome.method,
                            error: error.to_string(),
                            abc_index: Some(block.index),
                            abc_tag: Some(block.tag.to_string()),
                        });
                    }
                }
            }
            Err(error) => failures.push(CheckFailure {
                body: 0,
                method: 0,
                error: error.to_string(),
                abc_index: Some(block.index),
                abc_tag: Some(block.tag.to_string()),
            }),
        }
    }
    let status = if !failures.is_empty() {
        "body-errors"
    } else if !avm1_failures.is_empty() {
        "avm1-body-errors"
    } else if blocks.is_empty() {
        "no-abc"
    } else {
        "ok"
    };
    CheckReport {
        file: file.to_string(),
        bytes: data.len(),
        status: status.to_string(),
        bodies,
        failures,
        code_kind: kind.to_string(),
        avm1_blocks: avm1_blocks.len(),
        avm1_bodies,
        avm1_failures,
        ..CheckReport::default()
    }
}

/// One collected ABC block: raw ABC bytes with
/// their file identity, so body/decode failures
/// can name the block they belong to.
pub(crate) struct AbcBlock {
    /// Ordinal among the file's DoABC/DoABC2 tags
    /// in file order (empty blocks counted).
    pub index: usize,
    /// Tag name (`DoABC` for id 72, `DoABC2` for
    /// id 82; also for `Error` stubs).
    pub tag: &'static str,
    /// Raw ABC bytes (DoABC2 flags/name stripped).
    pub bytes: Vec<u8>,
}

/// Raw ABC byte blocks of every top-level DoABC tag.
/// Tags whose ABC decode failed during resolution land
/// in the `Error` fallback with the raw payload intact;
/// those blocks are collected too so the decode failure
/// surfaces as a body error instead of a false `no-abc`.
///
/// Zero-length ABC blocks are skipped: they carry
/// no ABC bytes at all, so there is nothing to
/// decode (upstream resolves a length-0 tag to an
/// `Error` TagStub, `SWFInputStream.java:1895-1899`,
/// and script export only takes `ABCContainerTag`
/// instances, `SWF.java:2802-2811` — empty decoy
/// blocks are invisible there, and uncountable
/// identical EOF failures here would be noise).
/// Non-empty blocks that fail to decode are still
/// surfaced above.
pub(crate) fn collect_abc_blocks(swf: &Swf) -> Vec<AbcBlock> {
    let mut blocks = Vec::new();
    let mut index = 0_usize;
    for tag in &swf.tags {
        let (tag_name, payload): (&'static str, Option<Vec<u8>>) = match tag {
            ResolvedTag::DoAbc(tag) => ("DoABC", Some(tag.abc_data.get_range_data())),
            ResolvedTag::DoAbc2(tag) => ("DoABC2", Some(tag.abc_data.get_range_data())),
            ResolvedTag::Error(stub) if stub.tag.id == 72 => (
                "DoABC",
                stub.payload_range().map(|payload| payload.get_range_data()),
            ),
            ResolvedTag::Error(stub) if stub.tag.id == 82 => (
                "DoABC2",
                stub.payload_range()
                    .map(|payload| strip_doabc2_prefix(&payload.get_range_data())),
            ),
            _ => continue,
        };
        let block_index = index;
        index += 1;
        let Some(bytes) = payload else {
            continue;
        };
        if bytes.is_empty() {
            continue;
        }
        blocks.push(AbcBlock {
            index: block_index,
            tag: tag_name,
            bytes,
        });
    }
    blocks
}

/// Strips the DoABC2 flags + name prefix, mirroring
/// `DoAbc2Tag::from_data`; malformed prefixes fall back
/// to the whole payload (the decode then fails visibly).
fn strip_doabc2_prefix(payload: &[u8]) -> Vec<u8> {
    if payload.len() > 4
        && let Some(end) = payload[4..].iter().position(|b| *b == 0)
    {
        return payload[5 + end..].to_vec();
    }
    payload.to_vec()
}

/// Sloppy-ABC warnings for raw SWF bytes
/// (empty on parse failure; never affects the
/// check outcome).
/// Read-only obfuscation-pattern counts for raw SWF
/// bytes (empty on parse failure; never affects the
/// check outcome;).
fn scan_obfuscation(data: &[u8], threads: usize) -> crate::obfuscation::ObfuscationCounts {
    match catch_unwind(AssertUnwindSafe(|| {
        Swf::from_bytes_with_threads(data, threads).map(|swf| {
            let blocks: Vec<Vec<u8>> = collect_abc_blocks(&swf)
                .into_iter()
                .map(|block| block.bytes)
                .collect();
            crate::obfuscation::scan_blocks(&blocks)
        })
    })) {
        Ok(Ok(counts)) => counts,
        _ => crate::obfuscation::ObfuscationCounts::default(),
    }
}

fn scan_warnings(data: &[u8], threads: usize) -> Vec<SloppyWarning> {
    match catch_unwind(AssertUnwindSafe(|| {
        Swf::from_bytes_with_threads(data, threads)
            .map(|swf| crate::warnings::warnings_for_swf(&swf))
    })) {
        Ok(Ok(warnings)) => warnings,
        _ => Vec::new(),
    }
}
