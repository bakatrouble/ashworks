//! Process-wide rayon pool cache (slice 13, FLEX-1):
//! batch hooks previously built a fresh thread pool per
//! call (~2ms at 32 threads on the profile box — the
//! dominant overhead on small/medium compiles at high
//! `jobs`). Pools are keyed by thread count and reused;
//! `collect` order is input-ordered regardless of pool,
//! so results are identical. Build failures are not
//! cached (callers fall back exactly as before).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

static POOLS: LazyLock<Mutex<HashMap<usize, Arc<rayon::ThreadPool>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Run `f` on one spawned std worker thread and join it
/// (FLEX-253): the sequential fallback for every parallel
/// seam in this crate (`jobs <= 1`, singletons, declines,
/// pool build failure), so sequential execution runs in
/// the same environment as the pool path — `cached_pool`
/// sets no `stack_size`, so the std spawned-thread default
/// stack matches the rayon worker default. The spawned
/// thread is independent of any enclosing pool (safe to
/// block-join from a rayon worker; never submit-and-wait
/// on the same pool). Worker panics resume on the caller
/// via `resume_unwind`, preserving panic semantics. A
/// failed spawn panics per `thread::scope` semantics.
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

pub(crate) fn cached_pool(threads: usize) -> Option<Arc<rayon::ThreadPool>> {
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
