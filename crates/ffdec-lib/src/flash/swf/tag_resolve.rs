// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parallel top-level tag-resolution seam
//! (FLEX-233; performance adaptation, NOT a Java
//! port — Java's `SWF` constructor resolves tags
//! sequentially via `readTagList`/`resolveTag`).
//!
//! Only the scheduling differs: independent tag
//! stubs are resolved on a rayon pool (the
//! `method_body::batch` pool pattern) and
//! collected in index order; the caller then
//! replays the serial Java constructor sequence
//! (`SWF.java:2515`: `checkInvalidSprites`,
//! character index, export/class assignment —
//! see `container::build`). The SHA-256 of the
//! uncompressed data (`SWF.java:708`) does not
//! depend on resolution, so on the parallel path
//! it is computed on a scoped side thread that
//! overlaps the pool.
//!
//! Fallbacks (outputs are identical either way):
//! an effective thread count of 1, fewer than
//! `MIN_PARALLEL_TAGS` stubs (pool-build cost
//! would dominate tiny tag lists), a caller
//! already inside a rayon pool (nested SWF loads
//! such as a `DefineBinaryData` inner SWF: the
//! outer pool already runs that tag in parallel
//! with its siblings, so nesting pools would
//! only oversubscribe), or a pool that fails to
//! build.
//!
//! Panic semantics: sequential resolution lets a
//! panicking tag constructor abort the parse.
//! Parallel workers catch per-tag panics and the
//! lowest-index panic payload is resumed after
//! the ordered collect, preserving that
//! observable first-failure behavior (constructor
//! `Err` results are already folded into
//! `ResolvedTag::Error` by `resolve_with`,
//! matching Java's `readTagList` catch).
//!
//! The `Send` precondition: tag stubs and
//! resolved tags are plain data over
//! `ByteArrayRange` windows (`original_range`
//! header window, `tag_stub.rs`), which migrated
//! from `Rc<[u8]>` to `Arc<[u8]>` backing for
//! this seam (see `byte_array_range` module doc).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use rayon::prelude::*;

use crate::flash::tags::gfx::resolve_gfx_tag::resolve_gfx_tag;
use crate::flash::tags::resolve_tag::{ResolvedTag, resolve_tag_with_version};
use crate::flash::tags::tag_stub::TagStub;

use super::save::sha256_hex;

/// Minimum stub count for the parallel path:
/// below this the rayon pool build dominates
/// the (microsecond-scale) per-tag resolve work.
pub const MIN_PARALLEL_TAGS: usize = 8;

/// Default worker count: available parallelism
/// capped at 16 (same rule as
/// `ffdec-cli::resolve_threads`).
#[must_use]
pub fn default_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().clamp(1, 16))
}

/// Resolves a requested thread count: `0` is the
/// capped default, `1` is sequential, any other
/// value passes through.
#[must_use]
pub fn effective_threads(requested: usize) -> usize {
    if requested == 0 {
        default_threads()
    } else {
        requested
    }
}

/// Resolves one stub exactly as the sequential
/// container build did (GFX dispatch included).
fn resolve_one(stub: &TagStub, gfx: bool, version: i32) -> ResolvedTag {
    if gfx {
        resolve_gfx_tag(stub, true)
    } else {
        resolve_tag_with_version(stub, Some(version))
    }
}

/// Sequential reference: stubs in list order on
/// the calling thread.
fn resolve_sequential(stubs: &[TagStub], gfx: bool, version: i32) -> Vec<ResolvedTag> {
    stubs
        .iter()
        .map(|stub| resolve_one(stub, gfx, version))
        .collect()
}

/// Parallel resolve on a fresh pool of `threads`
/// workers, collected in stub order. Returns
/// `None` when the pool fails to build (caller
/// falls back to sequential). A per-tag panic is
/// caught and the lowest-index payload resumed
/// after the collect (see module doc).
fn resolve_parallel(
    stubs: &[TagStub],
    gfx: bool,
    version: i32,
    threads: usize,
) -> Option<Vec<ResolvedTag>> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .ok()?;
    let outcomes: Vec<Result<ResolvedTag, Box<dyn std::any::Any + Send>>> = pool.install(|| {
        stubs
            .par_iter()
            .map(|stub| catch_unwind(AssertUnwindSafe(|| resolve_one(stub, gfx, version))))
            .collect()
    });
    let mut tags = Vec::with_capacity(outcomes.len());
    for outcome in outcomes {
        match outcome {
            Ok(tag) => tags.push(tag),
            Err(payload) => std::panic::resume_unwind(payload),
        }
    }
    Some(tags)
}

/// Resolves every top-level stub and hashes the
/// uncompressed data, returning both. `threads`
/// follows [`effective_threads`]; the parallel
/// path additionally requires at least
/// [`MIN_PARALLEL_TAGS`] stubs and a caller that
/// is not already inside a rayon pool (see
/// module doc for the fallback rules).
#[must_use]
pub fn resolve_tags_and_hash(
    stubs: &[TagStub],
    gfx: bool,
    version: i32,
    threads: usize,
    data: &Arc<[u8]>,
) -> (Vec<ResolvedTag>, String) {
    let effective = effective_threads(threads);
    let parallel = effective > 1
        && stubs.len() >= MIN_PARALLEL_TAGS
        && rayon::current_thread_index().is_none();
    if parallel {
        // Hash overlaps the pool on a side thread;
        // a pool-build failure falls back to the
        // sequential resolve inside the same scope.
        std::thread::scope(|scope| {
            let hash_handle = scope.spawn(|| sha256_hex(data));
            let tags = resolve_parallel(stubs, gfx, version, effective)
                .unwrap_or_else(|| resolve_sequential(stubs, gfx, version));
            let hash = match hash_handle.join() {
                Ok(hash) => hash,
                Err(payload) => std::panic::resume_unwind(payload),
            };
            (tags, hash)
        })
    } else {
        let tags = resolve_sequential(stubs, gfx, version);
        (tags, sha256_hex(data))
    }
}
