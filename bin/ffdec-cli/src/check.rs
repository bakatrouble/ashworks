// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ffdec check`: decompile-only validation. The SWF is
//! parsed with the `ffdec-lib` container, every `DoABC`
//! block is collected, and the export-reachable method
//! bodies are decompiled through the parallel batch
//! seam (`decompile_abc_reachable_bodies_parallel`):
//! Java's AS3 exporter converts only bodies reachable
//! from a script root, so orphan bodies are never
//! attempted here either. This is the
//! corpus gap-hunt verb: one process per file, fast to
//! start, and `--json` emits exactly one JSON object
//! line per invocation (unreadable input files are the
//! one exception: they report on stderr with exit 2 and
//! emit no JSON).
//!
//! Statuses: `ok` (every reachable body decompiled), `no-abc`
//! (no DoABC blocks), `body-errors` (at least one body
//! or ABC decode failed), `parse-error` (the SWF
//! container rejected the bytes), `panic` (the whole
//! check panicked outside a per-body catch). Exit `0`
//! for `ok` and `no-abc`, `1` for the rest, `2` for
//! usage/I/O failures before the check starts.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::ExitCode;

use ffdec_lib::flash::abc::types::method_body::reachable::decompile_abc_reachable_bodies_parallel;
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use serde::Serialize;
use std::collections::BTreeMap;

use crate::{one_line, panic_message};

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
#[derive(Debug, Serialize)]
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
}

impl CheckReport {
    fn synthetic(file: &str, bytes: usize, status: &str, error: String) -> Self {
        Self {
            file: file.to_string(),
            bytes,
            status: status.to_string(),
            bodies: 0,
            warnings: 0,
            warning_kinds: BTreeMap::new(),
            failures: vec![CheckFailure {
                body: 0,
                method: 0,
                error,
                abc_index: None,
                abc_tag: None,
            }],
            obf_dupbinop: 0,
            obf_junkjump: 0,
            obf_constcond: 0,
            simplify_diff: 0,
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
             obf_dupbinop={} obf_junkjump={} obf_constcond={} simplify_diff={}",
            report.status,
            report.file,
            report.bytes,
            report.bodies,
            report.failures.len(),
            report.warnings,
            report.obf_dupbinop,
            report.obf_junkjump,
            report.obf_constcond,
            report.simplify_diff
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
    if blocks.is_empty() {
        return CheckReport {
            file: file.to_string(),
            bytes: data.len(),
            status: "no-abc".to_string(),
            bodies: 0,
            warnings: 0,
            warning_kinds: BTreeMap::new(),
            failures: Vec::new(),
            obf_dupbinop: 0,
            obf_junkjump: 0,
            obf_constcond: 0,
            simplify_diff: 0,
        };
    }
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
    CheckReport {
        file: file.to_string(),
        bytes: data.len(),
        warnings: 0,
        warning_kinds: BTreeMap::new(),
        status: if failures.is_empty() {
            "ok"
        } else {
            "body-errors"
        }
        .to_string(),
        bodies,
        failures,
        obf_dupbinop: 0,
        obf_junkjump: 0,
        obf_constcond: 0,
        simplify_diff: 0,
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

fn scan_warnings(
    data: &[u8],
    threads: usize,
) -> Vec<ffdec_lib::flash::abc::sloppy_warnings::SloppyWarning> {
    match catch_unwind(AssertUnwindSafe(|| {
        Swf::from_bytes_with_threads(data, threads)
            .map(|swf| crate::warnings::warnings_for_swf(&swf))
    })) {
        Ok(Ok(warnings)) => warnings,
        _ => Vec::new(),
    }
}
