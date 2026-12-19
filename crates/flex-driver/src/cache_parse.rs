//! Parsed-unit cache gates (slice 4): entry encode/decode lives
//! in `cache_codec`; keying, capture, and restore live here and
//! in `cache_payload`/`cache_store`.

use crate::cache_hash::Hash64;
use crate::cache_payload::ParsedPayload;
use crate::cache_probe::content_fingerprint;
use crate::cache_store::{ParsePending, PersistentCache, source_identity, write_atomic};
use crate::{CompilationUnit, CompilerSlot, Source, SymbolTable, mime};

impl PersistentCache {
    /// Parse-stage gate at `parse1` entry (slice 4): fingerprint
    /// the unit from content/options/entry-symbols (everything
    /// available before parsing), try a decoded parsed entry,
    /// and on a hit replay the post-`parse1` delta onto `unit`.
    /// Returns `Some(true)` on a hit (skip `parse1`), `Some(false)`
    /// on a miss (run live; the key is pended for the post-`parse2`
    /// store), `None` when the source cannot be fingerprinted.
    pub(crate) fn parse_gate1(
        &mut self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut SymbolTable,
        slot: CompilerSlot,
        compiler_name: &str,
        seeds_symbols: bool,
    ) -> Option<bool> {
        let (key, content_hash) = self.parse_key(source, symbols, slot, compiler_name)?;
        let stored = std::fs::read(self.parsed_entry_path(key))
            .ok()
            .and_then(|bytes| ParsedPayload::decode(&bytes));
        // Slice 9: a base-key hit must also re-verify the
        // recorded source-path probes (existence + content);
        // any drift misses live and overwrites the entry.
        let verified = stored
            .as_ref()
            .is_some_and(|(stored_key, stored_content, payload)| {
                *stored_key == key
                    && *stored_content == content_hash
                    && crate::cache_probe::verify_probes(&self.probe_path, &payload.probes)
            });
        if let Some((_, _, payload)) = stored.filter(|_| verified) {
            payload.restore_parse1(unit);
            // Slice 8: replay the captured seeding effects with
            // `define`'s own first-wins rule, mirroring the live
            // seeding exactly (already-present names keep their
            // earlier registration, as in a cold compile).
            for (qname, origin) in &payload.seeded_symbols {
                symbols.define(qname, origin.as_str());
            }
            self.stats.parse_hits += 1;
            self.parse_pending.insert(
                source.name.clone(),
                ParsePending {
                    key,
                    content_hash,
                    restored: true,
                    payload: Some(payload),
                    pre_definitions: None,
                },
            );
            return Some(true);
        }
        self.parse_pending.insert(
            source.name.clone(),
            ParsePending {
                key,
                content_hash,
                restored: false,
                payload: None,
                pre_definitions: seeds_symbols.then(|| symbols.definitions().clone()),
            },
        );
        Some(false)
    }

    /// Preprocess peek (slice 4): a decodable parsed entry under
    /// the key computed with *preprocess-entry* symbols proves
    /// the validation-only `preprocess` calls of eligible
    /// adapters (text/bytes load + parse, no symbol reads) would
    /// succeed, so the stage may be skipped. The `parse1` gate
    /// recomputes with parse1-entry symbols and restores (or
    /// misses live) independently. The peek key is recorded so
    /// `finish_parse2` can store an alias copy under it when an
    /// earlier unit's `parse1` seeding moved the parse1-entry
    /// key away from it (FLEX-4 residuals; without the alias the
    /// peek misses on every warm compile for seeded units).
    pub(crate) fn has_parsed_entry(
        &mut self,
        source: &Source,
        symbols: &SymbolTable,
        slot: CompilerSlot,
        compiler_name: &str,
    ) -> bool {
        let Some((key, content_hash)) = self.parse_key(source, symbols, slot, compiler_name) else {
            return false;
        };
        self.parse_peek_keys.insert(source.name.clone(), key);
        std::fs::read(self.parsed_entry_path(key))
            .ok()
            .and_then(|bytes| ParsedPayload::decode(&bytes))
            .is_some_and(|(k, c, _)| k == key && c == content_hash)
    }

    /// Parse-stage gate at `parse2` entry: a restored unit skips
    /// the call and replays the captured post-`parse2` context.
    pub(crate) fn parse_gate2(&mut self, source_name: &str, unit: &mut CompilationUnit) -> bool {
        let Some(pending) = self.parse_pending.get(source_name) else {
            return false;
        };
        if !pending.restored {
            return false;
        }
        match &pending.payload {
            Some(payload) => {
                let payload = payload.clone();
                payload.restore_parse2_context(unit);
                true
            }
            None => false,
        }
    }

    /// Capture the post-`parse1` delta of a live-parsed unit
    /// into its pending slot (store deferred to `parse2` success).
    /// For seeding adapters (slice 8) the definitions `parse1`
    /// added over the entry snapshot ride the delta; a changed
    /// pre-existing value cannot be replayed define-if-absent,
    /// so it poisons the entry (no store).
    pub(crate) fn finish_parse1(
        &mut self,
        source_name: &str,
        unit: &CompilationUnit,
        symbols: &SymbolTable,
    ) {
        let Some(pending) = self.parse_pending.get_mut(source_name) else {
            return;
        };
        if pending.restored {
            return;
        }
        pending.payload = Some(ParsedPayload::capture(unit));
        // Slice 9: dedup recorded probes and fill hit content
        // hashes for warm re-verification.
        if let Some(payload) = pending.payload.as_mut() {
            crate::cache_probe::fill_probe_hashes(&mut payload.probes);
        }
        let Some(pre) = pending.pre_definitions.take() else {
            return;
        };
        let poisoned = pre
            .iter()
            .any(|(qname, origin)| symbols.definitions().get(qname) != Some(origin));
        if poisoned {
            pending.payload = None;
            return;
        }
        let mut seeded: Vec<(flex_ids::QName, flex_ids::Symbol)> = symbols
            .definitions()
            .iter()
            .filter(|(qname, _)| !pre.contains_key(*qname))
            .map(|(qname, origin)| (*qname, *origin))
            .collect();
        seeded.sort_by(|a, b| {
            a.0.dotted()
                .to_string()
                .cmp(&b.0.dotted().to_string())
                .then_with(|| a.1.cmp(&b.1))
        });
        if let Some(payload) = pending.payload.as_mut() {
            payload.seeded_symbols = seeded;
        }
    }

    /// Persist a live-parsed unit's entry after successful
    /// `parse2` (context captured now), and drop its pending slot.
    /// When the preprocess-peek key recorded at `preprocess`
    /// differs from the parse1-entry key, an alias copy of the
    /// same payload is also stored under the peek key (header
    /// key rewritten; alias writes are not counted in
    /// `parse_stores`, which counts logical units stored, but
    /// they are physical files `dir_size` accounts).
    pub(crate) fn finish_parse2(&mut self, source_name: &str, unit: &CompilationUnit) {
        let peek_key = self.parse_peek_keys.remove(source_name);
        let Some(mut pending) = self.parse_pending.remove(source_name) else {
            return;
        };
        if pending.restored {
            return;
        }
        let Some(payload) = pending.payload.as_mut() else {
            return;
        };
        payload.capture_parse2_context(unit);
        let bytes = payload.encode(pending.key, pending.content_hash);
        if write_atomic(&self.parsed_entry_path(pending.key), &bytes) {
            self.stats.parse_stores += 1;
        }
        if let Some(peek_key) = peek_key
            && peek_key != pending.key
        {
            let alias = payload.encode(peek_key, pending.content_hash);
            let _ = write_atomic(&self.parsed_entry_path(peek_key), &alias);
        }
    }

    /// Parse key (slice 4): options/config hashes, dispatch and
    /// source identity, the slice-3 content fingerprint, the
    /// entry symbol table (the catalog `parse1` reads), and
    /// metadata-type probe existence over the probe path (the
    /// scrape gate adds those deps only when the catalog knows
    /// the name). Computed before any parsing, from disk only.
    fn parse_key(
        &mut self,
        source: &Source,
        symbols: &SymbolTable,
        slot: CompilerSlot,
        compiler_name: &str,
    ) -> Option<(u64, u64)> {
        let content_hash = content_fingerprint(source, &self.probe_path)?;
        let mut hash = Hash64::new("flex-parse-key-v1");
        hash.count(self.options_hash);
        hash.count(self.config_hash);
        source_identity(&mut hash, source, slot, compiler_name);
        hash.count(content_hash);
        hash.count(self.memoized_symbols_hash(symbols));
        if source.mime != mime::ABC
            && let Ok(text) = source.load_text()
        {
            for name in crate::codegen::scrape_metadata_type_deps(&text) {
                hash.text(&name);
                hash.feed(&[u8::from(matches!(
                    self.probe_path.find_file(&name),
                    Ok(Some(_))
                ))]);
            }
        }
        // Census-origin contents framing: MXML frames every
        // framed extension (slice 8: harvest/folds/scrapes);
        // other adapters frame `.swc` origins only (slice 11:
        // ASC `parse1`'s package-function filter reads SWC ABC
        // script traits behind census names). Slice 9:
        // `find_file` outcomes ride the delta as recorded probes
        // re-verified at `parse_gate1`, not tree-framed here.
        hash.count(crate::cache_probe::census_origins_hash(
            symbols,
            &self.origin_hashes,
            source.mime != mime::MXML,
        ));
        Some((hash.finish(), content_hash))
    }
}
