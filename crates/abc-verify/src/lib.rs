//! `abc-verify`: read-only ABC verifier scanner over staged SWFs.
//!
//! The structural/stack verifier itself lives in `abc::verify` (registers,
//! branch boundaries, pool indices, stack/scope flow). This crate exposes it
//! over `swf-inspect`'s SWF tag walk and adds the one check the reader does
//! not expose: duplicate trait slot ids within a trait container. No product,
//! harness, or reader crate is modified.

use std::fmt;
use std::path::Path;
use std::path::PathBuf;

use abc::VerifyError as AbcVerifyError;
use clap::Parser;
use swf_inspect::{ParsedSwf, parse_bytes, parse_file};

/// `abc-verify` command line: one or more SWF files to scan.
///
/// The tool defines no options: every token is a file path, including
/// hyphen-leading ones (the pre-clap parser collected argv verbatim), so
/// the positional accepts hyphen values and help/version stay disabled.
#[derive(Debug, Parser)]
#[command(
    name = "abc-verify",
    disable_help_flag = true,
    disable_version_flag = true,
    arg_required_else_help = false
)]
pub struct Args {
    /// SWF files to verify.
    #[arg(value_name = "file.swf", required = true, allow_hyphen_values = true)]
    pub files: Vec<PathBuf>,
}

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
    match abc::verify_abc(data) {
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
