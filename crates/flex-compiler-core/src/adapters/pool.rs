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
