//! Parsed-unit cache entries + parse gates (slice 4, split
//! from `cache_codec`/`cache_store` for the layout cap).

use crate::cache_codec::Reader;
use crate::cache_codec::{put_assets, put_embeds, put_pairs, put_texts};
use crate::cache_hash::Hash64;
use crate::cache_mxml_codec::{put_mxml_model, put_parse_probes};
use crate::cache_parse_codec::{put_census, put_opt_bytes, put_resolve_state};
use crate::cache_payload::ParsedPayload;
use crate::cache_probe::content_fingerprint;
use crate::cache_store::{ParsePending, PersistentCache, source_identity, write_atomic};
use crate::{CompilationUnit, CompilerSlot, Source, SymbolTable, mime};

/// Parsed-unit entries (slice 4): distinct magic/version. v2
/// (slice 8) appends the MXML component model + seeded symbols;
/// v3 (slice 9) appends recorded source-path probes; v4 (slice 14)
/// inserts `licensed_class_reqs` after `extra_classes`.
const PARSE_MAGIC: &[u8; 8] = b"FLXPARSE";
const PARSE_VERSION: u32 = 4;

impl ParsedPayload {
    pub(crate) fn encode(&self, key: u64, content_hash: u64) -> Vec<u8> {
        self.encode_with(*PARSE_MAGIC, key, content_hash)
    }

    pub(crate) fn encode_with(&self, magic: [u8; 8], key: u64, content_hash: u64) -> Vec<u8> {
        let mut w = Vec::new();
        w.extend_from_slice(&magic);
        w.extend_from_slice(&PARSE_VERSION.to_le_bytes());
        w.extend_from_slice(&key.to_le_bytes());
        w.extend_from_slice(&content_hash.to_le_bytes());
        put_opt_bytes(&mut w, self.bytes.as_ref());
        put_texts(&mut w, &self.diagnostics);
        put_pairs(&mut w, &self.context_attrs);
        w.push(u8::from(self.has_asc_context));
        put_texts(&mut w, &self.definitions);
        put_pairs(&mut w, &self.defined_classes);
        put_texts(&mut w, &self.dependencies);
        put_texts(&mut w, &self.dependency_kinds);
        put_texts(&mut w, &self.referenced_names);
        put_texts(&mut w, &self.implements_interfaces);
        w.extend_from_slice(&self.implements_entry_ordinal.to_le_bytes());
        put_texts(&mut w, &self.mixins);
        put_texts(&mut w, &self.extra_classes);
        put_pairs(&mut w, &self.licensed_class_reqs);
        put_texts(&mut w, &self.resource_bundle_history);
        put_texts(&mut w, &self.resource_bundles);
        put_embeds(&mut w, &self.embeds);
        put_assets(&mut w, &self.assets);
        put_census(&mut w, &self.census);
        put_resolve_state(&mut w, &self.resolve_state);
        put_pairs(&mut w, &self.parse2_context_attrs);
        w.push(u8::from(self.parse2_has_asc_context));
        put_mxml_model(
            &mut w,
            &self.mxml_components,
            &self.mxml_known_defs,
            &self.seeded_symbols,
        );
        put_parse_probes(&mut w, &self.probes);
        w
    }

    pub(crate) fn decode(bytes: &[u8]) -> Option<(u64, u64, Self)> {
        Self::decode_with(*PARSE_MAGIC, bytes)
    }

    #[allow(
        clippy::cognitive_complexity,
        reason = "one linear field sequence in wire order; splitting would obscure the format"
    )]
    pub(crate) fn decode_with(magic: [u8; 8], bytes: &[u8]) -> Option<(u64, u64, Self)> {
        let mut r = Reader { bytes, pos: 0 };
        if r.take(magic.len())? != magic {
            return None;
        }
        if r.u32()? != PARSE_VERSION {
            return None;
        }
        let key = r.u64()?;
        let content_hash = r.u64()?;
        let mut payload = ParsedPayload {
            bytes: match r.u8()? {
                0 => None,
                1 => Some(r.bytes()?.to_vec()),
                _ => return None,
            },
            diagnostics: r.texts()?,
            context_attrs: r.pairs()?,
            has_asc_context: r.boolean()?,
            definitions: r.texts()?,
            defined_classes: r.pairs()?,
            dependencies: r.texts()?,
            dependency_kinds: r.texts()?,
            referenced_names: r.texts()?,
            implements_interfaces: r.texts()?,
            implements_entry_ordinal: r.u64()?,
            mixins: r.texts()?,
            extra_classes: r.texts()?,
            licensed_class_reqs: r.pairs()?,
            resource_bundle_history: r.texts()?,
            resource_bundles: r.texts()?,
            embeds: r.embeds()?,
            assets: r.assets()?,
            census: r.census()?,
            resolve_state: r.resolve_state()?,
            parse2_context_attrs: r.pairs()?,
            parse2_has_asc_context: r.boolean()?,
            mxml_components: Vec::new(),
            mxml_known_defs: Vec::new(),
            seeded_symbols: Vec::new(),
            probes: Vec::new(),
        };
        let (mxml_components, mxml_known_defs, seeded_symbols) = r.mxml_model()?;
        payload.mxml_components = mxml_components;
        payload.mxml_known_defs = mxml_known_defs;
        payload.seeded_symbols = seeded_symbols;
        payload.probes = r.parse_probes()?;
        if r.pos != bytes.len() {
            return None;
        }
        Some((key, content_hash, payload))
    }
}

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
                symbols.define(qname, origin);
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
                pre_definitions: seeds_symbols.then(|| symbols.definitions.clone()),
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
            .any(|(qname, origin)| symbols.definitions.get(qname) != Some(origin));
        if poisoned {
            pending.payload = None;
            return;
        }
        let mut seeded: Vec<(String, String)> = symbols
            .definitions
            .iter()
            .filter(|(qname, _)| !pre.contains_key(*qname))
            .map(|(qname, origin)| (qname.clone(), origin.clone()))
            .collect();
        seeded.sort();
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
