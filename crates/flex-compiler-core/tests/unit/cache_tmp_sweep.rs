//! Orphan write-temporary accounting + sweep (FLEX-4 residuals,
//! closing the slice-13 gap in `docs/workflow/incremental.md`):
//! `write_atomic` temporaries from killed compiles are counted
//! by `dir_size` (outside the prune entry cap) and swept by
//! `prune` once older than the lock stale threshold, while
//! fresh temporaries and real entries are left alone.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use flex_compiler_core::{CachePrunePolicy, PersistentCache};

fn scratch(tag: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-tmp-sweep-{tag}-{}-{n}", std::process::id()));
    for sub in ["entries", "parsed", "analyzed"] {
        std::fs::create_dir_all(dir.join(sub)).expect("cache subdir");
    }
    dir
}

fn dummy(path: &PathBuf, bytes: usize, mtime: SystemTime) -> PathBuf {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent");
    }
    std::fs::write(path, vec![7u8; bytes]).expect("dummy bytes");
    let file = std::fs::File::options()
        .write(true)
        .open(path)
        .expect("open dummy");
    file.set_modified(mtime).expect("set mtime");
    path.clone()
}

#[test]
fn orphan_tmps_counted_and_swept_when_stale() {
    let cache = scratch("sweep");
    let now = SystemTime::now();
    let old = now - Duration::from_secs(3600);
    let entry = dummy(&cache.join("entries/aaaaaaaaaaaaaaaa.bin"), 100, now);
    let stale_entry_tmp = dummy(
        &cache.join("entries/aaaaaaaaaaaaaaaa.tmp-999-ThreadId(2)"),
        40,
        old,
    );
    let fresh_tmp = dummy(
        &cache.join("parsed/bbbbbbbbbbbbbbbb.tmp-999-ThreadId(2)"),
        10,
        now,
    );
    let stale_index_tmp = dummy(&cache.join("index.tmp-999-ThreadId(2)"), 7, old);

    let size = PersistentCache::dir_size(&cache);
    assert_eq!(size.orphan_tmp_files, 3, "all tmps counted: {size:?}");
    assert_eq!(size.orphan_tmp_bytes, 57, "40+10+7: {size:?}");
    assert_eq!(size.entry_bytes(), 100, "cap quantity excludes tmps");
    assert_eq!(
        size.total_bytes(),
        size.entry_bytes() + size.index_bytes + size.orphan_tmp_bytes
    );

    // Default (unbounded) policy removes no entries but still
    // sweeps stale orphans.
    let report = PersistentCache::prune(&cache, &CachePrunePolicy::default());
    assert_eq!(report.files_removed, 0, "unbounded keeps entries");
    assert_eq!(report.tmp_files_removed, 2, "stale tmps swept: {report:?}");
    assert_eq!(report.tmp_bytes_removed, 47, "40+7: {report:?}");
    assert!(!stale_entry_tmp.exists(), "stale entry tmp gone");
    assert!(!stale_index_tmp.exists(), "stale index tmp gone");
    assert!(fresh_tmp.exists(), "fresh tmp (live write) survives");
    assert!(entry.exists(), "real entry survives");
    assert_eq!(
        report.size_after.orphan_tmp_bytes, 10,
        "only the fresh tmp remains counted"
    );
    assert_eq!(report.size_after.orphan_tmp_files, 1);
}

#[test]
fn missing_dir_reports_zero_orphans() {
    let missing =
        std::env::temp_dir().join(format!("flex-tmp-sweep-missing-{}", std::process::id()));
    let size = PersistentCache::dir_size(&missing);
    assert_eq!(size.orphan_tmp_files, 0);
    assert_eq!(size.orphan_tmp_bytes, 0);
}
