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
//! parses as a number (`1` = pool of one worker, `0` or an
//! invalid/unset value selects rayon's default pool, which is
//! bounded by the available parallelism and honours
//! `RAYON_NUM_THREADS`). The CLI exposes no `--threads` option,
//! so this is the only override. Every batch executes on the
//! pool at every thread count, tiny batches included
//! (FLEX-253: always pool, never inline; pool-build failure
//! panics immediately).

use std::sync::OnceLock;

use rayon::prelude::*;

/// Minimum batch size worth fanning out to the pool.
pub const PAR_MIN_BATCH: usize = 8;

/// Lazily built rayon pool for one top-level phase (`collect`
/// or `load`): built on first use, reused across every later
/// batch in the same phase.
pub struct ParPool {
    threads: usize,
    pool: OnceLock<rayon::ThreadPool>,
}

impl ParPool {
    /// Pool sized from `ASDOC_THREADS` (see module docs).
    #[must_use]
    pub fn new() -> Self {
        Self::with_threads(parse_threads(std::env::var("ASDOC_THREADS").ok()))
    }

    /// Pool with an explicit thread count (`0` = rayon default,
    /// `1` = pool of one worker).
    #[must_use]
    pub fn with_threads(threads: usize) -> Self {
        Self {
            threads,
            pool: OnceLock::new(),
        }
    }

    /// Map `items` through `f` on the pool, preserving input
    /// order exactly. Always pool-executes at every thread
    /// count (`1` = pool of one worker, tiny/empty batches
    /// included; FLEX-253: no serial fallback path).
    pub fn map<T, R, F>(&self, items: &[T], f: F) -> Vec<R>
    where
        T: Sync,
        R: Send,
        F: Fn(&T) -> R + Sync + Send,
    {
        self.pool().install(|| items.par_iter().map(&f).collect())
    }

    fn pool(&self) -> &rayon::ThreadPool {
        self.pool
            .get_or_init(|| flex_cli_kit::pool::build_pool(self.threads))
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
