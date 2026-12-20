//! `ashworks verify`: read-only ABC verifier scanner over staged SWFs.
//!
//! The structural/stack verifier itself lives in `ash_abc_core::verify` (registers,
//! branch boundaries, pool indices, stack/scope flow). This crate exposes it
//! over the `ash-inspect` SWF tag walk and adds the one check the reader does
//! not expose: duplicate trait slot ids within a trait container. The
//! `ashworks` binary's `verify` subcommand is the only front end (there is
//! no separate verify binary, so the LGPL split that forces separate
//! decompiler/transplant binaries does not apply here).

use std::fmt;
use std::path::Path;
use std::path::PathBuf;

use ash_abc_core::VerifyError as AbcVerifyError;
use ash_inspect::{ParsedSwf, parse_bytes, parse_file};

/// One-line usage printed to stderr when no files are named.
pub const USAGE: &str = "usage: ashworks verify <file.swf>...";

/// Help text for `ashworks verify --help` (stdout, exit 0).
pub const HELP: &str = "\
Verify the ABC units inside SWF files.

Usage: ashworks verify <file.swf>...

Each finding is printed as
  <file>: unit <unit> tag <tag>: <check> — <detail>
followed by a final `findings: <n>` summary line.

Exit codes: 0 = no findings, 1 = findings present,
2 = error (no files named, unreadable input, or malformed SWF/ABC).
";

mod traits;

/// Which verifier pass produced a finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Bytecode,
    Registers,
    JumpTargets,
    PoolIndices,
    TraitSlots,
}

impl fmt::Display for Check {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Bytecode => "bytecode",
            Self::Registers => "registers",
            Self::JumpTargets => "jump-targets",
            Self::PoolIndices => "pool-indices",
            Self::TraitSlots => "trait-slots",
        };
        f.write_str(s)
    }
}

/// One verifier finding for one ABC unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub unit: usize,
    pub tag: usize,
    pub name: Option<String>,
    pub check: Check,
    pub detail: String,
}

/// Scanner error (I/O or SWF/ABC decode).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerifyError {
    Io(String),
    Swf(String),
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(s) => write!(f, "io: {s}"),
            Self::Swf(s) => write!(f, "swf: {s}"),
        }
    }
}

impl std::error::Error for VerifyError {}

fn classify(error: &AbcVerifyError) -> Check {
    match error {
        AbcVerifyError::LocalIndexOutOfBounds { .. }
        | AbcVerifyError::ScopeUnderflow { .. }
        | AbcVerifyError::ScopeOverflow { .. } => Check::Registers,
        AbcVerifyError::BranchTargetMisaligned { .. }
        | AbcVerifyError::LookupSwitchUnsorted { .. }
        | AbcVerifyError::ExceptionMisaligned { .. } => Check::JumpTargets,
        AbcVerifyError::PoolIndexOutOfBounds { .. }
        | AbcVerifyError::MultinameKindMismatch { .. }
        | AbcVerifyError::MethodIndexOutOfBounds { .. }
        | AbcVerifyError::ClassIndexOutOfBounds { .. } => Check::PoolIndices,
        _ => Check::Bytecode,
    }
}

/// Verify one ABC payload. All checks are read-only; a failure never edits.
#[must_use]
pub fn verify_abc_bytes(data: &[u8], unit: usize, tag: usize, name: Option<&str>) -> Vec<Finding> {
    let mut out = Vec::new();
    let name = name.map(str::to_string);
    let finding = |check, detail: String| Finding {
        unit,
        tag,
        name: name.clone(),
        check,
        detail,
    };
    match ash_abc_core::verify_abc(data) {
        Ok(report) => {
            for failure in report.failures {
                out.push(finding(classify(&failure.error), failure.error.to_string()));
            }
        }
        Err(error) => out.push(finding(Check::Bytecode, error.to_string())),
    }
    match traits::duplicate_slots(data) {
        Ok(duplicates) => {
            for (container, slot) in duplicates {
                out.push(finding(
                    Check::TraitSlots,
                    format!("duplicate trait slot {slot} in {container}"),
                ));
            }
        }
        Err(error) => out.push(finding(
            Check::TraitSlots,
            format!("trait scan failed: {error}"),
        )),
    }
    out
}

/// Duplicate trait slot ids `(container, slot)` in one ABC image.
pub fn trait_slot_duplicates(bytes: &[u8]) -> Result<Vec<(String, u32)>, String> {
    traits::duplicate_slots(bytes)
}

fn verify_parsed(swf: &ParsedSwf) -> Vec<Finding> {
    let mut out = Vec::new();
    for (tag, abc) in swf.abc_units() {
        out.extend(verify_abc_bytes(
            &abc.data,
            abc.unit,
            tag,
            abc.name.as_deref(),
        ));
    }
    out
}

/// Scan a staged SWF path.
pub fn verify_swf_file(path: &Path) -> Result<Vec<Finding>, VerifyError> {
    let swf = parse_file(path).map_err(|e| VerifyError::Swf(e.to_string()))?;
    Ok(verify_parsed(&swf))
}

/// Scan in-memory SWF bytes.
pub fn verify_swf_bytes(data: &[u8]) -> Result<Vec<Finding>, VerifyError> {
    let swf = parse_bytes(data).map_err(|e| VerifyError::Swf(e.to_string()))?;
    Ok(verify_parsed(&swf))
}

/// Run the verifier over `files`, writing findings to `out` and the
/// first error line to `err`. Returns the process exit code: `0` no
/// findings, `1` findings present, `2` error (no files, or the first
/// unreadable/malformed input — later files are not scanned, exactly
/// as the former standalone binary behaved).
#[must_use]
pub fn run(files: &[PathBuf], out: &mut dyn fmt::Write, err: &mut dyn fmt::Write) -> u8 {
    if files.is_empty() {
        let _ = writeln!(err, "{USAGE}");
        return 2;
    }
    let mut total = 0usize;
    for path in files {
        match verify_swf_file(path) {
            Ok(findings) => {
                for finding in &findings {
                    let _ = writeln!(
                        out,
                        "{}: unit {} tag {}: {} — {}",
                        path.display(),
                        finding.unit,
                        finding.tag,
                        finding.check,
                        finding.detail
                    );
                }
                total += findings.len();
            }
            Err(error) => {
                let _ = writeln!(err, "{}: {error}", path.display());
                return 2;
            }
        }
    }
    let _ = writeln!(out, "findings: {total}");
    u8::from(total > 0)
}
