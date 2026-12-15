//! Driver-side cache gate: fingerprint a unit at `generate` entry
//! and either replay the stored effects (hit) or hand back the
//! pending key so the caller can store the fresh result. Kept out
//! of `driver/mod.rs` for the layout cap; the hook itself is the
//! seam `run_stage` calls at the `Generate` stage.

use crate::cache_store::{CacheStats, PendingUnit, PersistentCache};
use crate::{CompilationUnit, CompileConfig, CompilerSlot, Driver, Source, Stage, SymbolTable};

/// Open the configured cache, if any (I/O failure disables it).
pub(super) fn open_cache(config: &CompileConfig) -> Option<PersistentCache> {
    config
        .incremental_cache_dir
        .as_deref()
        .and_then(|dir| PersistentCache::open(dir, config))
}

/// Outcome of gating one unit's `generate` on the cache.
pub(super) enum Gate {
    /// Stored effects replayed; `generate` must be skipped.
    Hit,
    /// No usable entry; run `generate`, then store under this key.
    Miss(PendingUnit),
}

/// Fingerprint `unit` and try a restore. `None` cache (disabled or
/// unopenable) and uncacheable sources (unreadable text) both yield
/// `None` — the caller compiles clean.
pub(super) fn gate(
    cache: &mut Option<PersistentCache>,
    source: &Source,
    unit: &mut CompilationUnit,
    symbols: &SymbolTable,
    slot: CompilerSlot,
    compiler_name: &str,
) -> Option<Gate> {
    let cache = cache.as_mut()?;
    let pending = cache.begin_generate(source, unit, symbols, slot, compiler_name)?;
    if cache.try_restore(&pending, unit) {
        Some(Gate::Hit)
    } else {
        Some(Gate::Miss(pending))
    }
}

/// Persist a just-generated unit under its pending key.
pub(super) fn store_after(
    cache: &mut Option<PersistentCache>,
    pending: &PendingUnit,
    unit: &CompilationUnit,
) {
    if let Some(cache) = cache.as_mut() {
        cache.store(pending, unit);
    }
}

impl Driver<'_> {
    /// Persistent-cache counters for this driver, when the cache is
    /// enabled.
    #[must_use]
    pub fn cache_stats(&self) -> Option<CacheStats> {
        self.cache.as_ref().map(PersistentCache::stats)
    }

    /// Gate one stage entry on the cache: `Some(Hit)` replays stored
    /// `generate` effects, `Some(Miss)` carries the pending key to
    /// store after a live `generate`, `None` is a non-generate stage
    /// or an uncacheable source.
    pub(super) fn cache_gate(
        &mut self,
        stage: Stage,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &SymbolTable,
    ) -> Option<Gate> {
        if stage != Stage::Generate {
            return None;
        }
        let compiler = self.compiler_for(source)?;
        gate(
            &mut self.cache,
            source,
            unit,
            symbols,
            compiler.slot(),
            compiler.name(),
        )
    }
}
