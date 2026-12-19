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
#[must_use]
pub fn resolve_pool(jobs: usize, len: usize) -> Arc<rayon::ThreadPool> {
    let threads = if jobs == 0 { 0 } else { jobs.min(len.max(1)) };
    cached_pool(threads)
}

#[allow(
    clippy::expect_used,
    reason = "FLEX-253: pool build failure is a hard internal error, never a retry or inline fallback"
)]
pub fn cached_pool(threads: usize) -> Arc<rayon::ThreadPool> {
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

/// FLEX-253 contract for the three `rayon_batch*` helpers
/// below (and every adapter `*_batch` hook built on them or
/// on `crate::pool::resolve_pool` directly): work always
/// executes on the resolved pool (`jobs == 1` = pool of one
/// worker, tiny/empty inputs included) and always returns
/// its results — these helpers never decline. A hook's
/// `None` remains only as a capability signal at the driver
/// level (trait-default hooks), where the driver executes
/// the per-item work on the sweep pool instead; `None` never
/// routes work to a caller-thread loop.
#[must_use]
pub fn rayon_batch<T, U, F>(items: &[T], jobs: usize, f: F) -> Vec<U>
where
    T: Sync,
    F: Fn(&T) -> U + Send + Sync,
    U: Send,
{
    use rayon::prelude::*;
    let pool = resolve_pool(jobs, items.len());
    pool.install(|| items.par_iter().map(f).collect())
}

#[must_use]
pub fn rayon_batch_mut<T, U, F>(items: &mut [T], jobs: usize, f: F) -> Vec<U>
where
    T: Send,
    F: Fn(&mut T) -> U + Send + Sync,
    U: Send,
{
    use rayon::prelude::*;
    let pool = resolve_pool(jobs, items.len());
    pool.install(|| items.par_iter_mut().map(f).collect())
}

#[must_use]
pub fn rayon_batch_zip_mut<T, U, V, F>(a: &mut [T], b: &mut [U], jobs: usize, f: F) -> Vec<V>
where
    T: Send,
    U: Send,
    F: Fn(&mut T, &mut U) -> V + Send + Sync,
    V: Send,
{
    use rayon::prelude::*;
    let pool = resolve_pool(jobs, a.len());
    pool.install(|| {
        a.par_iter_mut()
            .zip(b.par_iter_mut())
            .map(|(x, y)| f(x, y))
            .collect()
    })
}
