//! `ParPool` fan-out (FLEX-235): indexed mapping preserves
//! input order at any thread count; tiny batches stay correct
//! on a wide pool; `ASDOC_THREADS` value parsing.

use flex_sdk_cli::asdoc::parpool::{PAR_MIN_BATCH, ParPool, parse_threads};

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
fn threads1_map_runs_on_pool_of_one_worker_not_the_caller() {
    // FLEX-253: `threads == 1` (and tiny batches) map on a
    // pool of one worker, never inline on the caller thread.
    let caller = std::thread::current().id();
    let pool = ParPool::with_threads(1);
    let items: Vec<usize> = (0..4).collect();
    let got = pool.map(&items, |_| std::thread::current().id());
    assert_eq!(got.len(), 4);
    assert!(
        got.iter().all(|id| *id != caller),
        "pool-of-one map must not run on the caller thread"
    );
    assert!(
        got.windows(2).all(|pair| pair[0] == pair[1]),
        "pool-of-one map is a single pool worker"
    );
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
