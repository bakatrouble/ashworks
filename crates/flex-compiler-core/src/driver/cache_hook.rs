//! Driver-side cache gate: fingerprint a unit at `generate` entry
//! and either replay the stored effects (hit) or hand back the
//! pending key so the caller can store the fresh result. Kept out
//! of `driver/mod.rs` for the layout cap; the hook itself is the
//! seam `run_stage` calls at the `Generate` stage.

use crate::cache_hash::{Hash64, symbols_hash};
use crate::cache_payload::ParsedPayload;
use crate::cache_probe::content_fingerprint;
use crate::cache_store::{
    AnalyzePending, CacheStats, PendingUnit, PersistentCache, source_identity, write_atomic,
};
use crate::resolve_state::UnitResolveState;
use crate::{
    CompilationUnit, CompileConfig, CompilerSlot, Driver, MultiName, Source, Stage, SymbolTable,
};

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

impl PersistentCache {
    /// `symbols_hash` memoized per compile (slice 12, gap 7): the
    /// framework-seeded table is re-sorted per unit per stage
    /// otherwise. Valid while table identity + mutation version +
    /// map lengths match (see `SymbolsMemo`); a miss recomputes
    /// with the identical `symbols_hash`, so keys never change.
    pub(crate) fn memoized_symbols_hash(&mut self, symbols: &SymbolTable) -> u64 {
        let definitions_addr = std::ptr::addr_of!(symbols.definitions) as usize;
        let version = symbols.version;
        let (definitions_len, bundles_len, multi_names_len) = (
            symbols.definitions.len(),
            symbols.resource_bundle_sources.len(),
            symbols.multi_names.len(),
        );
        if let Some(memo) = &self.symbols_memo
            && memo.definitions_addr == definitions_addr
            && memo.version == version
            && memo.definitions_len == definitions_len
            && memo.bundles_len == bundles_len
            && memo.multi_names_len == multi_names_len
        {
            return memo.hash;
        }
        let hash = symbols_hash(symbols);
        self.symbols_memo = Some(crate::cache_store::SymbolsMemo {
            definitions_addr,
            version,
            definitions_len,
            bundles_len,
            multi_names_len,
            hash,
        });
        hash
    }

    /// Sorted external-class views for `arc`, rebuilt only when a
    /// different shared table shows up (slice 12; serial fills mint
    /// a fresh Arc per unit and simply rebuild, as before).
    pub(crate) fn sorted_external_for(
        &mut self,
        arc: &std::sync::Arc<abc::emitter::ExternalClasses>,
    ) -> &crate::cache_external::SortedExternal {
        let hit = matches!(
            &self.external_memo,
            Some((held, _)) if std::sync::Arc::ptr_eq(held, arc)
        );
        if !hit {
            self.external_memo = Some((
                std::sync::Arc::clone(arc),
                crate::cache_external::sorted_external(arc),
            ));
        }
        match &self.external_memo {
            Some((_, sorted)) => sorted,
            None => unreachable!("external memo was just populated"),
        }
    }

    /// Analyze gate at `analyze1` entry (slice 5): fingerprint
    /// from content/options/entry symbols, replay a verified
    /// post-`analyze4` delta on a hit. Driver resolve phases
    /// between passes still run live on the restored state
    /// (idempotent: promoted names sit in histories, remaining
    /// unresolved retry identically). `Some(true)` = hit.
    pub(crate) fn analyze_gate1(
        &mut self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &SymbolTable,
        slot: CompilerSlot,
        compiler_name: &str,
    ) -> Option<bool> {
        let content_hash = content_fingerprint(source, &self.probe_path)?;
        let mut hash = Hash64::new("flex-analyze-key-v1");
        hash.count(self.options_hash);
        hash.count(self.config_hash);
        source_identity(&mut hash, source, slot, compiler_name);
        hash.count(content_hash);
        hash.count(self.memoized_symbols_hash(symbols));
        // Slice 10: SWC archive contents behind census definitions
        // (member-table reads during analyze) — `.swc`-only, like
        // the generate key, so source-sibling hits keep.
        hash.count(crate::cache_probe::census_origins_hash(
            symbols,
            &self.origin_hashes,
            true,
        ));
        let key = hash.finish();
        let stored = std::fs::read(self.analyzed_entry_path(key))
            .ok()
            .and_then(|bytes| ParsedPayload::decode_analyze(&bytes));
        // Slice 10: recorded analyze probes must re-verify too
        // (source-path catalog lookups during the passes).
        let verified = stored
            .as_ref()
            .is_some_and(|(stored_key, stored_content, payload)| {
                *stored_key == key
                    && *stored_content == content_hash
                    && crate::cache_probe::verify_probes(&self.probe_path, &payload.probes)
            });
        if let Some((_, _, payload)) = stored.filter(|_| verified) {
            payload.restore_parse1(unit);
            self.stats.analyze_hits += 1;
            self.analyze_pending.insert(
                source.name.clone(),
                AnalyzePending {
                    key,
                    content_hash,
                    restored: true,
                },
            );
            return Some(true);
        }
        self.analyze_pending.insert(
            source.name.clone(),
            AnalyzePending {
                key,
                content_hash,
                restored: false,
            },
        );
        Some(false)
    }

    /// Persist the post-`analyze4` delta of a live-analyzed
    /// unit (errors never reach here: a failed pass aborts the
    /// compile before `finish_analyze_stage`).
    pub(crate) fn finish_analyze(&mut self, source_name: &str, unit: &CompilationUnit) {
        let Some(pending) = self.analyze_pending.remove(source_name) else {
            return;
        };
        if pending.restored {
            return;
        }
        let mut payload = ParsedPayload::capture(unit);
        // Slice 10: dedup + hash the analyze-pass probe records
        // (accumulated on the unit by the ASC adapter).
        crate::cache_probe::fill_probe_hashes(&mut payload.probes);
        let bytes = payload.encode_analyze(pending.key, pending.content_hash);
        if write_atomic(&self.analyzed_entry_path(pending.key), &bytes) {
            self.stats.analyze_stores += 1;
        }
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
    /// Re-register one category's recorded promotions into the
    /// shared MultiName cache (FLEX-4 key-stability fix); see
    /// `docs/workflow/incremental.md`. No-op when cache is off.
    pub(super) fn replay_promotions(
        &self,
        units: &[CompilationUnit],
        symbols: &mut SymbolTable,
        pick: fn(&UnitResolveState) -> &Vec<(MultiName, String)>,
        committed: &dyn Fn(&CompilationUnit) -> bool,
    ) {
        if self.cache.is_none() {
            return;
        }
        for unit in units {
            if !committed(unit) {
                continue;
            }
            for (name, qname) in pick(&unit.resolve_state) {
                symbols.register_multi_name(name, qname);
            }
        }
    }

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
    /// Parse-stage gate (slice 4): `true` when the stage must be
    /// skipped (restored delta replayed). Eligibility is the
    /// adapter's `parse_caching_eligible`; ineligible adapters
    /// and non-parse stages always run live.
    pub(super) fn parse_gate(
        &mut self,
        stage: Stage,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut SymbolTable,
    ) -> bool {
        match stage {
            Stage::Preprocess => {
                let Some(compiler) = self.compiler_for(source) else {
                    return false;
                };
                if !compiler.parse_caching_eligible() {
                    return false;
                }
                let (slot, name) = (compiler.slot(), compiler.name());
                match self.cache.as_mut() {
                    Some(cache) => cache.has_parsed_entry(source, symbols, slot, name),
                    None => false,
                }
            }
            Stage::Parse1 => {
                let Some(compiler) = self.compiler_for(source) else {
                    return false;
                };
                if !compiler.parse_caching_eligible() {
                    return false;
                }
                let (slot, name) = (compiler.slot(), compiler.name());
                match self.cache.as_mut() {
                    Some(cache) => matches!(
                        cache.parse_gate1(
                            source,
                            unit,
                            symbols,
                            slot,
                            name,
                            compiler.parse1_seeds_symbols(),
                        ),
                        Some(true)
                    ),
                    None => false,
                }
            }
            Stage::Parse2 => match self.cache.as_mut() {
                Some(cache) => cache.parse_gate2(&source.name, unit),
                None => false,
            },
            _ => false,
        }
    }

    /// Post-stage parse bookkeeping: capture after live `parse1`,
    /// persist after live `parse2` (see `PersistentCache`).
    pub(super) fn finish_parse(
        &mut self,
        stage: Stage,
        source_name: &str,
        unit: &CompilationUnit,
        symbols: &SymbolTable,
    ) {
        let Some(cache) = self.cache.as_mut() else {
            return;
        };
        match stage {
            Stage::Parse1 => cache.finish_parse1(source_name, unit, symbols),
            Stage::Parse2 => cache.finish_parse2(source_name, unit),
            _ => {}
        }
    }

    /// Analyze-stage gate (slice 5): `true` when the pass must
    /// be skipped (entry restored at analyze1, or restored
    /// pending carried into analyze2..4). Eligibility and the
    /// entry-symbol key live in `PersistentCache::analyze_gate1`.
    pub(super) fn analyze_gate(
        &mut self,
        stage: Stage,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &SymbolTable,
    ) -> bool {
        match stage {
            Stage::Analyze1 => {
                let Some(compiler) = self.compiler_for(source) else {
                    return false;
                };
                if !compiler.analyze_caching_eligible() {
                    return false;
                }
                let (slot, name) = (compiler.slot(), compiler.name());
                match self.cache.as_mut() {
                    Some(cache) => {
                        matches!(
                            cache.analyze_gate1(source, unit, symbols, slot, name),
                            Some(true)
                        )
                    }
                    None => false,
                }
            }
            Stage::Analyze2 | Stage::Analyze3 | Stage::Analyze4 => match self.cache.as_ref() {
                Some(cache) => cache
                    .analyze_pending
                    .get(&source.name)
                    .is_some_and(|pending| pending.restored),
                None => false,
            },
            _ => false,
        }
    }

    /// Persist the post-`analyze4` delta after a live pass 4.
    pub(super) fn finish_analyze_stage(
        &mut self,
        stage: Stage,
        source_name: &str,
        unit: &CompilationUnit,
    ) {
        if stage != Stage::Analyze4 {
            return;
        }
        if let Some(cache) = self.cache.as_mut() {
            cache.finish_analyze(source_name, unit);
        }
    }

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
