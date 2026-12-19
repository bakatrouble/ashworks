//! The single rayon pool helper for kit-based tools and
//! the seams that delegate to it: every parallel seam
//! executes on a pool executor — `1` = pool of one worker,
//! tiny/empty inputs included; there is no sequential
//! fallback path. Pool build failure panics immediately —
//! no retry, no fallback, no inline execution on the
//! caller thread (FLEX-253 directive; `flex-compiler-core`'s
//! cached variant lives inside that crate, this helper
//! keeps the fresh-pool semantics the legacy
//! `flex-sdk-cli::build_pool` had).

/// Build a rayon pool with `threads` workers.
#[expect(
    clippy::expect_used,
    reason = "FLEX-253: pool build failure is a hard internal error, never a retry or inline fallback"
)]
#[must_use]
pub fn build_pool(threads: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .expect("FLEX-253: thread pool build failed; refusing inline fallback")
}

/// Resolve pool threads for a seam at `len` items
/// (`threads == 0` = rayon default; otherwise capped at the
/// item count, minimum 1).
#[must_use]
pub fn resolve_threads(threads: usize, len: usize) -> usize {
    if threads == 0 {
        0
    } else {
        threads.min(len.max(1))
    }
}
