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
    /// Worker cap for parallel method-body remapping (slice 15);
    /// `1` (default) keeps the serial order/code path.
    pub jobs: usize,
}

impl Default for MergeOptions {
    fn default() -> Self {
        Self {
            debug: false,
            keep_metadata: default_keep_metadata(),
            peephole: true,
            jobs: 1,
        }
    }
}

/// One remapped method body (slice 15 parallel merge).
pub(crate) type RemappedBody = Result<(Vec<u8>, Vec<model::Exc>), MergeError>;

/// Merge failure.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
pub enum MergeError {
    /// No inputs.
    #[error("nothing to merge")]
    Empty,
    /// Input decode failure (offset + detail).
    #[error("abc decode: {0}")]
    Decode(String),
    /// Unknown opcode byte in a method body.
    #[error("unknown opcode 0x{0:02x}")]
    UnknownOpcode(u8),
    /// Truncated method-body code.
    #[error("truncated method-body code")]
    TruncatedCode,
    /// Branch/exception target that is not an instruction boundary.
    #[error("branch target 0x{0:x} is not an instruction start")]
    BadTarget(u32),
    /// Internal index error (never on valid inputs).
    #[error("bad index: {0}")]
    BadIndex(String),
}

// Manual `From` (not `#[from]`): `Decode` carries a formatted `String`,
// and changing it to `reader::Error` would alter the public variant type.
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

    // Slice 15: parallel method-body remap. After interning,
    // each body's remap (parse + peephole + operand rewrite)
    // is a pure function of the interned state, so bodies
    // precompute concurrently and emit consumes them in the
    // original order — byte-identical output, first error in
    // body order surfaces during emit exactly as serial.
    // FLEX-253: bodies always precompute — on the pool at
    // `jobs > 1`, otherwise on one spawned worker (never
    // inline in emit). Zero bodies stay `None` (zero work).
    let mut precomputed: Option<Vec<Vec<Option<RemappedBody>>>> = None;
    let total_bodies: usize = merger.files.iter().map(|f| f.bodies.len()).sum();
    if total_bodies > 0 {
        let flat: Vec<(usize, usize)> = merger
            .files
            .iter()
            .enumerate()
            .flat_map(|(file, f)| (0..f.bodies.len()).map(move |body| (file, body)))
            .collect();
        let pool = if options.jobs > 1 {
            cached_pool(options.jobs.min(total_bodies))
        } else {
            None
        };
        let remap_one = |&(file, body): &(usize, usize)| {
            let record = &merger.files[file].bodies[body];
            remap::remap_code(
                &merger,
                file,
                &record.code,
                merger.method_base[file],
                merger.class_base[file],
                &record.exceptions,
            )
        };
        let results: Vec<RemappedBody> = match pool {
            Some(pool) => {
                use rayon::prelude::*;
                pool.install(|| flat.par_iter().map(&remap_one).collect())
            }
            None => run_on_worker(|| flat.iter().map(&remap_one).collect()),
        };
        let mut remapped: Vec<Vec<Option<RemappedBody>>> = merger
            .files
            .iter()
            .map(|f| (0..f.bodies.len()).map(|_| None).collect())
            .collect();
        for ((file, body), result) in flat.into_iter().zip(results) {
            remapped[file][body] = Some(result);
        }
        precomputed = Some(remapped);
    }

    let mut w = Writer::new();
    w.write_u16(minor);
    w.write_u16(major);
    emit::write_merged(&mut w, &mut merger, minor, precomputed)?;
    Ok(w.into_inner())
}

/// Run `f` on one spawned std worker thread and join it
/// (FLEX-253): the sequential fallback for the merge and
/// optimizer parallel seams (`jobs <= 1`, singletons, pool
/// build failure), so sequential execution runs in the
/// same environment as the rayon pool path — `cached_pool`
/// sets no `stack_size`, so the std spawned-thread default
/// stack matches the rayon worker default. Worker panics
/// resume on the caller via `resume_unwind`, preserving
/// panic semantics. A failed spawn panics per
/// `thread::scope` semantics (never inline).
pub(crate) fn run_on_worker<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    std::thread::scope(|scope| {
        let handle = scope.spawn(f);
        match handle.join() {
            Ok(value) => value,
            Err(payload) => std::panic::resume_unwind(payload),
        }
    })
}

/// Process-wide rayon pool cache (slice 15, mirrors the
/// compiler-core slice-13 cache): merge calls previously
/// had no pool at all; caching by thread count avoids a
/// fresh build per merge. Build failures stay uncached
/// (caller falls back to the serial emit path).
pub(crate) fn cached_pool(threads: usize) -> Option<std::sync::Arc<rayon::ThreadPool>> {
    use std::sync::{Arc, LazyLock, Mutex};
    static POOLS: LazyLock<Mutex<std::collections::HashMap<usize, Arc<rayon::ThreadPool>>>> =
        LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));
    if let Ok(map) = POOLS.lock()
        && let Some(pool) = map.get(&threads)
    {
        return Some(Arc::clone(pool));
    }
    let pool = Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .ok()?,
    );
    if let Ok(mut map) = POOLS.lock() {
        map.insert(threads, Arc::clone(&pool));
    }
    Some(pool)
}
