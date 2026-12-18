//! Shared bounded rayon pools for the parallel
//! package paths (symbol render on write, symbol
//! resolve on read).
//!
//! Mirrors the process-wide pool caches elsewhere
//! in the workspace: pools are keyed by thread
//! count and reused (building a pool per call
//! costs milliseconds at high thread counts);
//! build failures are not cached, so callers fall
//! back to their serial loop. Collects over these
//! pools are index-ordered, so results match the
//! serial loops exactly regardless of thread count.
//!
//! `jobs` convention at every call site: `0` means
//! the default (available parallelism), `1` means
//! serial — callers that already run inside an
//! outer worker pool pass `1` to decline instead
//! of nesting a second pool — and `jobs > 1` caps
//! the pool at that many workers. Tiny inputs
//! never take a pool: dispatch overhead would
//! dominate the work.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

/// Inputs below this count always run serially.
const MIN_PARALLEL_ITEMS: usize = 4;

static POOLS: LazyLock<Mutex<HashMap<usize, Arc<rayon::ThreadPool>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn cached_pool(threads: usize) -> Option<Arc<rayon::ThreadPool>> {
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

/// Run `f` on one spawned std worker thread and join it
/// (FLEX-253): the sequential fallback for the `pool_for`
/// seams, so sequential execution runs in the same
/// environment as the pool path (`cached_pool` sets no
/// `stack_size`, so the std spawned-thread default stack
/// matches the rayon worker default). Worker panics resume
/// on the caller via `resume_unwind`. A failed spawn panics
/// per `thread::scope` semantics.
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

/// The pool to use for `len` independent items,
/// or `None` to run the serial loop on one spawned worker
/// via [`run_on_worker`] (tiny input, `jobs <= 1` after
/// resolving `0` to the default, or pool build failure) —
/// never inline on the caller thread (FLEX-253).
pub(crate) fn pool_for(jobs: usize, len: usize) -> Option<Arc<rayon::ThreadPool>> {
    if len < MIN_PARALLEL_ITEMS {
        return None;
    }
    let threads = if jobs == 0 {
        std::thread::available_parallelism().map_or(1, usize::from)
    } else {
        jobs
    };
    if threads <= 1 {
        return None;
    }
    cached_pool(threads.min(len))
}
