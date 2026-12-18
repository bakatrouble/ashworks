//! Bounded rayon fan-out shared by the two parallel phases
//! (FLEX-235): level-synchronous BFS parsing in `select` and
//! pure SWC loads in `swcinput`.
//!
//! Callers map an input slice to an indexed `Vec` and merge the
//! results serially in input order, so completion order can never
//! leak into output order, dedup precedence, or error precedence:
//! parallel results are identical to the serial loops by
//! construction.
//!
//! Thread count: the `ASDOC_THREADS` environment variable when it
//! parses as a number (`1` forces the serial path, `0` or an
//! invalid/unset value selects rayon's default pool, which is
//! bounded by the available parallelism and honours
//! `RAYON_NUM_THREADS`). The CLI exposes no `--threads` option,
//! so this is the only override. Batches below
//! [`PAR_MIN_BATCH`] always run serially — pool dispatch costs
//! more than parsing a handful of tiny files — and a pool that
//! fails to build falls back to the serial path as well. Every
//! nonempty serial fallback runs on one spawned worker
//! (FLEX-253, `crate::run_on_worker`).

use std::sync::OnceLock;

use rayon::prelude::*;

/// Minimum batch size worth fanning out to the pool.
pub const PAR_MIN_BATCH: usize = 8;

/// Lazily built rayon pool for one top-level phase (`collect`
/// or `load`): built on the first batch that qualifies, reused
/// across every later batch in the same phase.
pub struct ParPool {
    threads: usize,
    pool: OnceLock<Option<rayon::ThreadPool>>,
}

impl ParPool {
    /// Pool sized from `ASDOC_THREADS` (see module docs).
    #[must_use]
    pub fn new() -> Self {
        Self::with_threads(parse_threads(std::env::var("ASDOC_THREADS").ok()))
    }

    /// Pool with an explicit thread count (`0` = rayon default,
    /// `1` = always serial).
    #[must_use]
    pub fn with_threads(threads: usize) -> Self {
        Self {
            threads,
            pool: OnceLock::new(),
        }
    }

    /// Map `items` through `f`, preserving input order exactly.
    /// Serial when the batch is tiny, when serial was requested
    /// (`threads == 1`), or when the pool cannot be built — in
    /// every serial case (nonempty batch) on one spawned
    /// worker (FLEX-253).
    pub fn map<T, R, F>(&self, items: &[T], f: F) -> Vec<R>
    where
        T: Sync,
        R: Send,
        F: Fn(&T) -> R + Sync + Send,
    {
        if items.is_empty() {
            return Vec::new();
        }
        if items.len() < PAR_MIN_BATCH || self.threads == 1 {
            return crate::run_on_worker(|| items.iter().map(&f).collect());
        }
        match self.pool() {
            Some(pool) => pool.install(|| items.par_iter().map(&f).collect()),
            None => crate::run_on_worker(|| items.iter().map(&f).collect()),
        }
    }

    fn pool(&self) -> Option<&rayon::ThreadPool> {
        self.pool
            .get_or_init(|| {
                rayon::ThreadPoolBuilder::new()
                    .num_threads(self.threads)
                    .build()
                    .ok()
            })
            .as_ref()
    }
}

impl Default for ParPool {
    fn default() -> Self {
        Self::new()
    }
}

/// `ASDOC_THREADS` value → thread count (`0` = rayon default).
#[doc(hidden)]
#[must_use]
pub fn parse_threads(value: Option<String>) -> usize {
    value
        .and_then(|raw| raw.trim().parse::<usize>().ok())
        .unwrap_or(0)
}
