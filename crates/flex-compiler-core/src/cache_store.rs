//! Persistent per-unit cache (slice 1): on-disk `generate` results
//! keyed by a fingerprint of every input `generate` can observe.
//! Port analogue of `flex2.compiler.PersistenceStore`
//! (`PersistenceStore.java:75`): Java persists whole units in one
//! monolithic `<output>.cache` gated by format versions/SWC checksums;
//! this slice persists one entry per unit under an opt-in directory
//! (see `docs/workflow/incremental.md`). Reuse rule: skip only on a
//! full-key match (content, signature, pre-generate state, symbols,
//! driver knobs, adapter options). Verdicts mirror
//! `validateCompilationUnits` (`CompilerAPI.java:1851`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::cache::Freshness;
use crate::cache_hash::{Hash64, signature_hash, unit_state_hash};
use crate::cache_payload::ParsedPayload;
use crate::cache_payload::UnitPayload;
use crate::cache_probe::content_fingerprint;
use crate::{CompilationUnit, CompileConfig, CompilerSlot, Source, SourcePath, SymbolTable};

/// Counters for one compile run with the cache enabled.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    /// Units whose `generate` was skipped via a verified hit.
    pub hits: u64,
    /// Content-changed, stable signature (recompiled alone).
    pub stable_signature_updates: u64,
    /// Cache misses that recompiled (new/changed/corrupt/options).
    pub updates: u64,
    /// Entries written to disk this run.
    pub stores: u64,
    /// Units whose `parse1`/`parse2` were skipped via hit (slice 4).
    pub parse_hits: u64,
    /// Parsed entries written to disk this run.
    pub parse_stores: u64,
    /// Units whose analyze passes were skipped via hit (slice 5).
    pub analyze_hits: u64,
    /// Analyzed entries written to disk this run.
    pub analyze_stores: u64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct IndexEntry {
    pub(crate) key: u64,
    pub(crate) content_hash: u64,
    pub(crate) signature_hash: u64,
}

/// Pre-`generate` fingerprint, carried across the call for storing.
#[derive(Debug, Clone)]
pub(crate) struct PendingUnit {
    source_name: String,
    pub(crate) key: u64,
    pub(crate) content_hash: u64,
    signature_hash: u64,
    verdict: Freshness,
}

/// Persistent per-unit cache rooted at one directory.
#[derive(Debug)]
pub struct PersistentCache {
    pub(crate) dir: PathBuf,
    pub(crate) options_hash: u64,
    pub(crate) config_hash: u64,
    /// Source-path probe surface for `generate` (slice 3), from config.
    pub(crate) probe_path: SourcePath,
    index: HashMap<String, IndexEntry>,
    /// Names whose in-memory index entry changed since the last
    /// successful save (store or hit-restore): the locked merge
    /// in `save_index` applies only these over the on-disk index,
    /// so a stale in-memory line never overwrites a fresher one
    /// another process saved after this cache opened.
    index_dirty: HashSet<String>,
    pub(crate) stats: CacheStats,
    /// Per-compile parse-gate state by source name (slice 4).
    pub(crate) parse_pending: HashMap<String, ParsePending>,
    /// Preprocess-peek keys by source name (FLEX-4 residuals):
    /// the parse key computed with preprocess-entry symbols.
    /// When it differs from the parse1-entry key (an earlier
    /// unit seeded symbols during `parse1`), `finish_parse2`
    /// stores an alias copy under it so the next warm compile's
    /// peek finds the entry and skips `preprocess`.
    pub(crate) parse_peek_keys: HashMap<String, u64>,
    pub(crate) analyze_pending: HashMap<String, AnalyzePending>,
    /// Per-compile census-origin hashes (slice 8): read once each.
    pub(crate) origin_hashes: std::sync::Mutex<HashMap<String, Option<u64>>>,
    /// Per-compile symbols-hash memo (slice 12; see `SymbolsMemo`).
    pub(crate) symbols_memo: Option<SymbolsMemo>,
    /// Per-compile sorted-external memo (slice 12).
    pub(crate) external_memo: Option<crate::cache_external::ExternalMemo>,
}

/// Memoized `symbols_hash` for one table state (slice 12): valid
/// while identity + mutation `version` + map lengths match (lengths
/// catch direct writes bypassing the version-bumping methods).
#[derive(Debug, Clone, Copy)]
pub(crate) struct SymbolsMemo {
    pub(crate) definitions_addr: usize,
    pub(crate) version: u64,
    pub(crate) definitions_len: usize,
    pub(crate) bundles_len: usize,
    pub(crate) multi_names_len: usize,
    pub(crate) hash: u64,
}

/// In-flight analyze-cache state for one source (slice 5).
#[derive(Debug)]
pub(crate) struct AnalyzePending {
    pub(crate) key: u64,
    pub(crate) content_hash: u64,
    pub(crate) restored: bool,
}

/// In-flight parse-cache state for one source (slice 4).
#[derive(Debug)]
pub(crate) struct ParsePending {
    pub(crate) key: u64,
    pub(crate) content_hash: u64,
    pub(crate) restored: bool,
    pub(crate) payload: Option<ParsedPayload>,
    /// Entry census snapshot for seeding adapters (slice 8);
    /// `None` for adapters whose `parse1` never defines.
    pub(crate) pre_definitions: Option<HashMap<String, String>>,
}

impl PersistentCache {
    /// Open (creating if needed) the cache under `dir`. Any I/O
    /// failure disables the cache (`None`) and the compile proceeds
    /// clean — the reference logs the load failure and rebuilds
    /// (`Mxmlc.java:240-255`).
    #[must_use]
    pub fn open(dir: &Path, config: &CompileConfig) -> Option<Self> {
        std::fs::create_dir_all(dir.join("entries")).ok()?;
        std::fs::create_dir_all(dir.join("parsed")).ok()?;
        std::fs::create_dir_all(dir.join("analyzed")).ok()?;
        let mut hash = Hash64::new("flex-cache-options-v1");
        hash.text(&config.incremental_options);
        let options_hash = hash.finish();
        let mut hash = Hash64::new("flex-cache-config-v1");
        hash.boolean(config.conservative);
        hash.boolean(config.strict);
        hash.count(u64::from(config.factor));
        let config_hash = hash.finish();
        let probe_path = SourcePath::from_directories(
            config
                .incremental_source_path
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
            false,
        );
        let mut cache = PersistentCache {
            dir: dir.to_path_buf(),
            options_hash,
            config_hash,
            probe_path,
            index: HashMap::new(),
            index_dirty: HashSet::new(),
            stats: CacheStats::default(),
            parse_pending: HashMap::new(),
            parse_peek_keys: HashMap::new(),
            analyze_pending: HashMap::new(),
            origin_hashes: std::sync::Mutex::new(HashMap::new()),
            symbols_memo: None,
            external_memo: None,
        };
        cache.load_index();
        Some(cache)
    }

    #[must_use]
    pub fn stats(&self) -> CacheStats {
        self.stats
    }

    fn entry_path(&self, key: u64) -> PathBuf {
        self.dir.join("entries").join(format!("{key:016x}.bin"))
    }

    pub(crate) fn parsed_entry_path(&self, key: u64) -> PathBuf {
        self.dir.join("parsed").join(format!("{key:016x}.bin"))
    }

    pub(crate) fn analyzed_entry_path(&self, key: u64) -> PathBuf {
        self.dir.join("analyzed").join(format!("{key:016x}.bin"))
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("index.v1")
    }

    fn load_index(&mut self) {
        self.index = crate::cache_ops::read_index(&self.index_path());
    }

    /// Persist the verdict index under the cache-dir lock as a
    /// merge, never a whole-snapshot overwrite: re-read the
    /// on-disk index, apply this process's dirty entries (stored
    /// or hit-restored since the last save) over it, and write
    /// the union back. Concurrent compilers therefore cannot
    /// lose each other's lines (the pre-lock behavior — each
    /// process saved the snapshot it loaded at open — dropped
    /// every line another process stored after that open). A
    /// dirty name both processes updated resolves last-save-wins
    /// for that name only, matching sequential semantics. If the
    /// lock cannot be acquired, the save is skipped and the dirty
    /// set kept for the next store; the entry payloads are
    /// already durable via tmp+rename, and hits never consult
    /// the index, so nothing observable is lost beyond verdict
    /// freshness.
    fn save_index(&mut self) {
        if self.index_dirty.is_empty() {
            return;
        }
        let Some(_lock) = crate::cache_lock::DirLock::acquire(&self.dir) else {
            return;
        };
        let mut merged = crate::cache_ops::read_index(&self.index_path());
        for name in &self.index_dirty {
            if let Some(entry) = self.index.get(name) {
                merged.insert(name.clone(), *entry);
            }
        }
        write_atomic(
            &self.index_path(),
            crate::cache_ops::index_body(&merged).as_bytes(),
        );
        self.index = merged;
        self.index_dirty.clear();
    }

    /// Fingerprint one unit at `generate` entry. `None` when the
    /// source text cannot be loaded (the live `generate` will surface
    /// the same error the clean pipeline does).
    pub(crate) fn begin_generate(
        &mut self,
        source: &Source,
        unit: &CompilationUnit,
        symbols: &SymbolTable,
        slot: CompilerSlot,
        compiler_name: &str,
    ) -> Option<PendingUnit> {
        let content_hash = content_fingerprint(source, &self.probe_path)?;
        let signature = signature_hash(unit);
        let mut hash = Hash64::new("flex-unit-key-v1");
        hash.count(self.options_hash);
        hash.count(self.config_hash);
        source_identity(&mut hash, source, slot, compiler_name);
        // `content_hash` already frames the source bytes and every
        // referenced file's bytes (see `content_fingerprint`).
        hash.count(content_hash);
        hash.count(signature);
        let external = self.sorted_external_for(&unit.external_classes);
        let unit_state = unit_state_hash(unit, external);
        hash.count(unit_state);
        let symbols_hash = self.memoized_symbols_hash(symbols);
        hash.count(symbols_hash);
        // Slice 10: SWC archive contents behind census definitions
        // (generate-time member-table/package-function reads) —
        // `.swc`-only so source-sibling stable-signature hits keep.
        let census_origins =
            crate::cache_probe::census_origins_hash(symbols, &self.origin_hashes, true);
        hash.count(census_origins);
        let key = hash.finish();
        let verdict = self.verdict_for(&source.name, content_hash, signature);
        Some(PendingUnit {
            source_name: source.name.clone(),
            key,
            content_hash,
            signature_hash: signature,
            verdict,
        })
    }

    fn verdict_for(&self, name: &str, content_hash: u64, signature: u64) -> Freshness {
        let Some(entry) = self.index.get(name) else {
            return Freshness::Updated;
        };
        if entry.content_hash == content_hash {
            Freshness::Fresh
        } else if entry.signature_hash == signature {
            Freshness::UpdatedStableSignature
        } else {
            Freshness::Updated
        }
    }

    /// Try to replay a stored `generate` onto `unit`. A hit requires
    /// the entry file to decode and its header hashes to match the
    /// pending key exactly; anything else is a miss (and, for a
    /// previously seen source, a verdict-counted update).
    pub(crate) fn try_restore(
        &mut self,
        pending: &PendingUnit,
        unit: &mut CompilationUnit,
    ) -> bool {
        let stored = std::fs::read(self.entry_path(pending.key))
            .ok()
            .and_then(|bytes| UnitPayload::decode(&bytes));
        // Slice 10: recorded generate probes must also re-verify
        // (deps_refresh catalog lookups); drift misses live.
        let verified = stored
            .as_ref()
            .is_some_and(|(key, content_hash, signature, payload)| {
                *key == pending.key
                    && *content_hash == pending.content_hash
                    && *signature == pending.signature_hash
                    && crate::cache_probe::verify_probes(&self.probe_path, &payload.probes)
            });
        if let Some((_, _, _, payload)) = stored.filter(|_| verified) {
            payload.restore(unit);
            self.stats.hits += 1;
            self.index.insert(
                pending.source_name.clone(),
                IndexEntry {
                    key: pending.key,
                    content_hash: pending.content_hash,
                    signature_hash: pending.signature_hash,
                },
            );
            self.index_dirty.insert(pending.source_name.clone());
            return true;
        }
        match pending.verdict {
            Freshness::UpdatedStableSignature => self.stats.stable_signature_updates += 1,
            // `Fresh` here means the index remembered this content but
            // the entry is gone/corrupt or the key moved (options,
            // cross-unit inputs): still an update, not a stable one.
            Freshness::Fresh | Freshness::Updated => self.stats.updates += 1,
        }
        false
    }

    /// Persist the post-`generate` unit under the pending key.
    pub(crate) fn store(&mut self, pending: &PendingUnit, unit: &CompilationUnit) {
        let Some(payload) = UnitPayload::capture(unit) else {
            return;
        };
        let bytes = payload.encode(pending.key, pending.content_hash, pending.signature_hash);
        if write_atomic(&self.entry_path(pending.key), &bytes) {
            self.stats.stores += 1;
        }
        self.index.insert(
            pending.source_name.clone(),
            IndexEntry {
                key: pending.key,
                content_hash: pending.content_hash,
                signature_hash: pending.signature_hash,
            },
        );
        self.index_dirty.insert(pending.source_name.clone());
        self.save_index();
    }
}

/// Dispatch + source-identity framing shared by the generate
/// and parse keys (slot, compiler name, source fields).
pub(crate) fn source_identity(
    hash: &mut Hash64,
    source: &Source,
    slot: CompilerSlot,
    compiler_name: &str,
) {
    hash.text(&format!("{slot:?}"));
    hash.text(compiler_name);
    hash.text(&source.name);
    hash.text(&source.mime);
    hash.text(&source.owner);
    hash.boolean(source.is_internal);
    hash.boolean(source.is_root);
    hash.boolean(source.is_debuggable);
    hash.text(&format!("{:?}", source.generated_kind));
    hash.boolean(source.debug_file_verbatim);
    hash.opt_text(source.relative_path.as_ref());
}

/// Atomic write: tmp sibling + rename, so a killed compile never
/// leaves a half-written entry behind — readers only ever open
/// the old or the new complete file. The tmp name carries pid +
/// thread id (slice 40), so concurrent processes and threads
/// share no tmp path. No `fsync`: a power loss can still leave
/// an empty/corrupt entry, which the decode+hash gates treat as
/// a miss and heal — never a stale hit.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> bool {
    let thread = std::thread::current().id();
    let tmp = path.with_extension(format!("tmp-{}-{thread:?}", std::process::id()));
    if std::fs::write(&tmp, bytes).is_err() {
        return false;
    }
    std::fs::rename(&tmp, path).is_ok()
}
