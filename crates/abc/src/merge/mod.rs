//! ABC merge (`flex2.tools.PostLink.merge` + `macromedia.abc.Encoder` with
//! `ConstantPool.merge` / `IndexHistory`).
//!
//! Java map:
//!
//! - `PostLink.run(Movie)`: with `optimize` every frame's `DoABC`s merge
//!   into one `DoABC(name = "frameN", flag = lazy)`; without `optimize`
//!   each `DoABC` is re-encoded alone (name kept, metadata still stripped,
//!   debugging still stripped when `!debug`, peephole off). A frame with
//!   no `DoABC`s is left alone; a frame that fails to merge is left alone
//!   (`skipFrame` → `continue`).
//! - `PostLink.merge`: `Encoder(major, minor)` (last file wins — the loop
//!   overwrites per decoder), `addConstantPools` (lazy `IndexHistory`
//!   interning: an entry is interned on first reference, in decode-visit
//!   order, duplicates collapse), `disableDebugging` when `!debug`
//!   (method names zeroed, `METHOD_HasParamNames` cleared, `OP_debug*`
//!   dropped, private-namespace names zeroed), `removeMetadata` always
//!   with `addMetadataToKeep` for the keep list, `enablePeepHole` only
//!   when `optimize` (a peephole gap here — see below), `configure`,
//!   then section loops in order: methods, metadata, instances, classes,
//!   scripts, bodies; `toABC` concatenates.
//! - `IndexHistory.calculateIndex` / `decodeOnDemand`: per `(pool, kind,
//!   old)` reference order; `getIndex` returns 0 for index 0 (null stays
//!   null); namespaces intern their name string first, nssets their
//!   member namespaces, multinames their sub-indices — so dependencies
//!   land before their referrer.
//! - `ByteArrayPool2` (metadata): identical entries dedup across files;
//!   the merged metadata array is 0-based (trait refs map old→new, `-1`
//!   entries are trimmed, which can clear the trait metadata flag).
//! - `BytecodeBuffer2.getIndex`: plain concatenation — method/class refs
//!   shift by the per-file base with no zero special-case.
//! - `BytecodeBuffer3` (opcodes): two passes; branch `s24`s are rewritten
//!   relative to the new instruction end (`lookupswitch` relative to the
//!   opcode, like `updateOffset(oldPos+1, oldPos, ...)`); exception
//!   ranges map through the same offset table (unmapped → 0, like
//!   `getOffset`); an unresolvable branch keeps its original `s24`
//!   (mirrors pass 1 surviving when pass 2 cannot `updateOffset` — only
//!   reachable from unreachable code, per bug #149141).
//!
//! Gaps (explicit, not hidden): the Encoder peephole (`opat`/`rewind`
//! rewrites) is NOT run, and neither is `adobe.abc.GlobalOptimizer`.
//! Merged payloads are therefore larger than the reference's; counts,
//! names, order and validity match. `minor == 15` 4-field exceptions are
//! supported; decimal pools are supported structurally.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "ABC u30 pool indices, method/class bases and opcode s24 offsets are bounded by the AVM2 encoding"
)]

mod emit;
mod intern;
mod lookup;
// Shared with `crate::verify` (full-file decode for `verify_abc`).
pub(crate) mod model;
mod operands;
mod parse;
mod peephole;
mod pool;
mod remap;

use std::collections::HashSet;

use crate::reader::Writer;

// Namespace kinds that carry a name string.
pub(crate) const NS_KINDS: [u8; 7] = [
    crate::constant_pool::C_PRIVATE_NS,
    crate::constant_pool::C_NAMESPACE,
    crate::constant_pool::C_PACKAGE_NS,
    crate::constant_pool::C_PACKAGE_INTERNAL_NS,
    crate::constant_pool::C_PROTECTED_NS,
    crate::constant_pool::C_EXPLICIT_NS,
    crate::constant_pool::C_STATIC_PROTECTED_NS,
];

// Method flags (`ActionBlockConstants`).
pub(crate) const METHOD_HAS_OPTIONAL: u8 = 0x08;
pub(crate) const METHOD_HAS_PARAM_NAMES: u8 = 0x80;
// Instance flags.
pub(crate) const CLASS_FLAG_PROTECTED: u8 = 0x08;
// Trait metadata flag (high nibble).
pub(crate) const TRAIT_FLAG_METADATA: u8 = 0x04;

/// Metadata kept across the merge (`StandardDefs.DefaultAS3Metadata`:
/// `Bindable`, `Managed`, `ChangeEvent`, `NonCommittingChangeEvent`,
/// `Transient`). `FlexMovie.getMetadata` unions more in at runtime; the
/// [`MergeOptions`] default is this static set.
pub const DEFAULT_KEEP_METADATA: &[&str] = &[
    "Bindable",
    "Managed",
    "ChangeEvent",
    "NonCommittingChangeEvent",
    "Transient",
];

/// Default keep set as owned strings (for [`MergeOptions::default`]).
#[must_use]
pub fn default_keep_metadata() -> HashSet<String> {
    DEFAULT_KEEP_METADATA
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// Merge knobs (the `PostLink(debug, optimize)` ctor subset that affects
/// the ABC bytes; `optimize` itself lives one level up — merged vs
/// per-script — in `flex-linker::postlink`).
#[derive(Clone, Debug)]
pub struct MergeOptions {
    /// Keep debugging artifacts (method names, param names, `OP_debug*`
    /// opcodes, private-namespace names). `false` mirrors the default
    /// release link (`disableDebugging`).
    pub debug: bool,
    /// Metadata names surviving `removeMetadata` (reference: the
    /// `DefaultAS3Metadata` set above plus `FlexMovie` metadata).
    pub keep_metadata: HashSet<String>,
    /// Run the Encoder peephole (`PostLink.merge` `enablePeepHole`, on
    /// with `optimize`). `false` emits every body as decoded.
    pub peephole: bool,
}

impl Default for MergeOptions {
    fn default() -> Self {
        Self {
            debug: false,
            keep_metadata: default_keep_metadata(),
            peephole: true,
        }
    }
}

/// Merge failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergeError {
    /// No inputs.
    Empty,
    /// Input decode failure (offset + detail).
    Decode(String),
    /// Unknown opcode byte in a method body.
    UnknownOpcode(u8),
    /// Truncated method-body code.
    TruncatedCode,
    /// Branch/exception target that is not an instruction boundary.
    BadTarget(u32),
    /// Internal index error (never on valid inputs).
    BadIndex(String),
}

impl std::fmt::Display for MergeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "nothing to merge"),
            Self::Decode(detail) => write!(f, "abc decode: {detail}"),
            Self::UnknownOpcode(op) => write!(f, "unknown opcode 0x{op:02x}"),
            Self::TruncatedCode => write!(f, "truncated method-body code"),
            Self::BadTarget(pos) => {
                write!(f, "branch target 0x{pos:x} is not an instruction start")
            }
            Self::BadIndex(detail) => write!(f, "bad index: {detail}"),
        }
    }
}

impl std::error::Error for MergeError {}

impl From<crate::reader::Error> for MergeError {
    fn from(e: crate::reader::Error) -> Self {
        Self::Decode(e.to_string())
    }
}

/// Merge many ABC files into one.
///
/// Pool entries dedup first-reference-first (reference order: methods,
/// metadata, instances, classes, scripts, bodies; file by file);
/// method/class/script entries concatenate in input order with index
/// remapping; method bodies are opcode-rewritten with branch fixups.
/// Script ordering is preserved (concatenation in input order).
pub fn merge_abcs(inputs: &[&[u8]], options: &MergeOptions) -> Result<Vec<u8>, MergeError> {
    if inputs.is_empty() {
        return Err(MergeError::Empty);
    }
    let mut files = Vec::with_capacity(inputs.len());
    for bytes in inputs {
        files.push(model::decode_one(bytes)?);
    }
    // Last file wins for the version (mirrors the `PostLink.merge`
    // decoder loop overwriting `majorVersion`/`minorVersion`).
    let (minor, major) = files.last().map_or(
        (crate::abc::MINOR_DEFAULT, crate::abc::MAJOR_DEFAULT),
        |f| (f.minor, f.major),
    );

    let mut method_base = Vec::with_capacity(files.len());
    let mut class_base = Vec::with_capacity(files.len());
    let mut acc_methods = 0u32;
    let mut acc_classes = 0u32;
    for f in &files {
        method_base.push(acc_methods);
        class_base.push(acc_classes);
        acc_methods += u32::try_from(f.methods.len())
            .map_err(|_| MergeError::BadIndex("too many methods".to_string()))?;
        acc_classes += u32::try_from(f.instances.len())
            .map_err(|_| MergeError::BadIndex("too many classes".to_string()))?;
    }

    let mut merger = intern::Merger::new(
        files,
        options.debug,
        options.peephole,
        &options.keep_metadata,
        method_base,
        class_base,
    );
    merger.intern_all()?;

    let mut w = Writer::new();
    w.write_u16(minor);
    w.write_u16(major);
    emit::write_merged(&mut w, &mut merger, minor)?;
    Ok(w.into_inner())
}
