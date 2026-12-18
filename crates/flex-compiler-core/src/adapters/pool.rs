//! Process-wide rayon pool cache (slice 13, FLEX-1):
//! batch hooks previously built a fresh thread pool per
//! call (~2ms at 32 threads on the profile box — the
//! dominant overhead on small/medium compiles at high
//! `jobs`). Pools are keyed by thread count and reused;
//! `collect` order is input-ordered regardless of pool,
//! so results are identical at every thread count.
//!
//! FLEX-253 (superseding directive): every parallel seam
//! in this crate executes on the resolved pool —
//! `jobs == 1` is a pool of one worker, tiny/empty inputs
//! included; there is no sequential fallback path and no
//! caller-thread execution of seam work. Pool build
//! failure panics immediately with a clear message — no
//! retry, no fallback, no inline (ffdec-lib's
//! Builder+inline pattern differs for its explicit
//! 256MiB-stack workers). Pools set no `stack_size`, so
//! the rayon worker default stack applies uniformly.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

static POOLS: LazyLock<Mutex<HashMap<usize, Arc<rayon::ThreadPool>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Resolve the pool for a seam (`jobs == 0` = rayon
/// default via `num_threads(0)`; otherwise `jobs` capped
/// at the item count, minimum 1).
pub(crate) fn resolve_pool(jobs: usize, len: usize) -> Arc<rayon::ThreadPool> {
    let threads = if jobs == 0 { 0 } else { jobs.min(len.max(1)) };
    cached_pool(threads)
}

#[allow(
    clippy::expect_used,
    reason = "FLEX-253: pool build failure is a hard internal error, never a retry or inline fallback"
)]
pub(crate) fn cached_pool(threads: usize) -> Arc<rayon::ThreadPool> {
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
