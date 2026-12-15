//! Persistent-cache flag (slice 1), kept out of `args.rs` for the
//! layout cap. Port-only surface; see `docs/workflow/incremental.md`.

use clap::Parser;

/// `--incremental-cache-dir` (port-only): enables the persistent
/// per-unit cache rooted at the given directory. Absent (the
/// default) disables the cache entirely.
#[derive(Debug, Default, Parser)]
pub(crate) struct CacheArgs {
    #[arg(long = "incremental-cache-dir", value_name = "dir")]
    pub(crate) incremental_cache_dir: Option<String>,
}
