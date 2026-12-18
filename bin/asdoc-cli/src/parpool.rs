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
//! fails to build falls back to the serial path as well.

use std::sync::OnceLock;

use rayon::prelude::*;

/// Minimum batch size worth fanning out to the pool.
pub(crate) const PAR_MIN_BATCH: usize = 8;

/// Lazily built rayon pool for one top-level phase (`collect`
/// or `load`): built on the first batch that qualifies, reused
/// across every later batch in the same phase.
pub(crate) struct ParPool {
    threads: usize,
    pool: OnceLock<Option<rayon::ThreadPool>>,
}

impl ParPool {
    /// Pool sized from `ASDOC_THREADS` (see module docs).
    pub(crate) fn new() -> Self {
        Self::with_threads(parse_threads(std::env::var("ASDOC_THREADS").ok()))
    }

    /// Pool with an explicit thread count (`0` = rayon default,
    /// `1` = always serial).
    pub(crate) fn with_threads(threads: usize) -> Self {
        Self {
            threads,
            pool: OnceLock::new(),
        }
    }

    /// Map `items` through `f`, preserving input order exactly.
    /// Serial when the batch is tiny, when serial was requested
    /// (`threads == 1`), or when the pool cannot be built.
    pub(crate) fn map<T, R, F>(&self, items: &[T], f: F) -> Vec<R>
    where
        T: Sync,
        R: Send,
        F: Fn(&T) -> R + Sync + Send,
    {
        if items.len() < PAR_MIN_BATCH || self.threads == 1 {
            return items.iter().map(f).collect();
        }
        match self.pool() {
            Some(pool) => pool.install(|| items.par_iter().map(&f).collect()),
            None => items.iter().map(f).collect(),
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

/// `ASDOC_THREADS` value → thread count (`0` = rayon default).
fn parse_threads(value: Option<String>) -> usize {
    value
        .and_then(|raw| raw.trim().parse::<usize>().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "unit tests: fail loudly on bugs"
    )]

    use super::*;

    fn squares(n: usize) -> Vec<usize> {
        (0..n).map(|i| i * i).collect()
    }

    #[test]
    fn map_preserves_input_order_at_any_thread_count() {
        let items: Vec<usize> = (0..64).collect();
        for threads in [1_usize, 2, 4, 0] {
            let pool = ParPool::with_threads(threads);
            let got: Vec<usize> = pool.map(&items, |i| i * i);
            assert_eq!(got, squares(64), "threads={threads}");
        }
    }

    #[test]
    fn tiny_batches_stay_correct_on_wide_pool() {
        let pool = ParPool::with_threads(4);
        for n in 0..PAR_MIN_BATCH {
            let items: Vec<usize> = (0..n).collect();
            assert_eq!(pool.map(&items, |i| i * i), squares(n), "n={n}");
        }
    }

    #[test]
    fn env_value_parsing() {
        assert_eq!(parse_threads(None), 0);
        assert_eq!(parse_threads(Some("1".into())), 1);
        assert_eq!(parse_threads(Some(" 8 ".into())), 8);
        assert_eq!(parse_threads(Some("0".into())), 0);
        assert_eq!(parse_threads(Some("many".into())), 0);
        assert_eq!(parse_threads(Some("-2".into())), 0);
    }
}
