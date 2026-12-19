//! Shared bounded rayon pools for the parallel
//! package paths (symbol render on write, symbol
//! resolve on read).
//!
//! Mirrors the process-wide pool caches elsewhere
//! in the workspace: pools are keyed by thread
//! count and reused (building a pool per call
//! costs milliseconds at high thread counts).
//! Collects over these pools are index-ordered, so
//! results match at every thread count.
//!
//! `jobs` convention at every call site: `0` means
//! the default (available parallelism), `1` means
//! a pool of one worker, and `jobs > 1` caps the
//! pool at that many workers. Every seam executes
//! on the resolved pool at every value — no serial
//! fallback, tiny inputs included (FLEX-253
//! superseding directive; cached pools amortize
//! the trivial empty/singleton installs). Pool
//! build failure panics immediately — no retry, no
//! inline fallback.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

static POOLS: LazyLock<Mutex<HashMap<usize, Arc<rayon::ThreadPool>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[expect(
    clippy::expect_used,
    reason = "FLEX-253: pool build failure is a hard internal error, never a retry or inline fallback"
)]
fn cached_pool(threads: usize) -> Arc<rayon::ThreadPool> {
    if let Ok(map) = POOLS.lock()
        && let Some(pool) = map.get(&threads)
    {
        return Arc::clone(pool);
    }
    let pool = Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("FLEX-253: thread pool build failed; refusing inline fallback"),
    );
    if let Ok(mut map) = POOLS.lock() {
        map.insert(threads, Arc::clone(&pool));
    }
    pool
}

/// The pool to use for `len` independent items
/// (always a pool: `jobs == 0` resolves to available
/// parallelism, `jobs == 1` is a pool of one worker,
/// otherwise `jobs` capped at the item count).
pub(crate) fn pool_for(jobs: usize, len: usize) -> Arc<rayon::ThreadPool> {
    let threads = if jobs == 0 {
        std::thread::available_parallelism().map_or(1, usize::from)
    } else {
        jobs
    };
    cached_pool(threads.min(len.max(1)))
}
