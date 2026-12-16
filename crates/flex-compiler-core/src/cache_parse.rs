//! Parsed-unit cache entries + parse gates (slice 4, split
//! from `cache_codec`/`cache_store` for the layout cap).

use crate::cache_codec::Reader;
use crate::cache_codec::{
    put_assets, put_bytes, put_embeds, put_len, put_opt_text, put_pairs, put_text, put_texts,
};
use crate::cache_hash::{Hash64, symbols_hash};
use crate::cache_payload::ParsedPayload;
use crate::cache_probe::content_fingerprint;
use crate::cache_store::{ParsePending, PersistentCache, source_identity, write_atomic};
use crate::resolve_state::{MultiName, UnitResolveState};
use crate::{CompilationUnit, CompilerSlot, Source, SymbolTable, mime};

/// Parsed-unit entries (slice 4): distinct magic/version.
const PARSE_MAGIC: &[u8; 8] = b"FLXPARSE";
const PARSE_VERSION: u32 = 1;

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
        put_texts(&mut w, &self.resource_bundle_history);
        put_texts(&mut w, &self.resource_bundles);
        put_embeds(&mut w, &self.embeds);
        put_assets(&mut w, &self.assets);
        put_census(&mut w, &self.census);
        put_resolve_state(&mut w, &self.resolve_state);
        put_pairs(&mut w, &self.parse2_context_attrs);
        w.push(u8::from(self.parse2_has_asc_context));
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
        let payload = ParsedPayload {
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
            resource_bundle_history: r.texts()?,
            resource_bundles: r.texts()?,
            embeds: r.embeds()?,
            assets: r.assets()?,
            census: r.census()?,
            resolve_state: r.resolve_state()?,
            parse2_context_attrs: r.pairs()?,
            parse2_has_asc_context: r.boolean()?,
        };
        if r.pos != bytes.len() {
            return None;
        }
        Some((key, content_hash, payload))
    }
}

fn put_opt_bytes(w: &mut Vec<u8>, value: Option<&Vec<u8>>) {
    match value {
        Some(bytes) => {
            w.push(1);
            put_bytes(w, bytes);
        }
        None => w.push(0),
    }
}

fn put_multiname(w: &mut Vec<u8>, name: &MultiName) {
    put_texts(w, &name.namespaces);
    put_text(w, &name.local);
}

fn put_multinames(w: &mut Vec<u8>, names: &[MultiName]) {
    put_len(w, names.len());
    for name in names {
        put_multiname(w, name);
    }
}

fn put_histories(w: &mut Vec<u8>, history: &[(MultiName, String)]) {
    put_len(w, history.len());
    for (name, qname) in history {
        put_multiname(w, name);
        put_text(w, qname);
    }
}

fn put_resolve_state(w: &mut Vec<u8>, state: &UnitResolveState) {
    put_multinames(w, &state.inheritance);
    put_multinames(w, &state.namespaces);
    put_multinames(w, &state.types);
    put_multinames(w, &state.expressions);
    put_histories(w, &state.inheritance_history);
    put_histories(w, &state.namespace_history);
    put_histories(w, &state.type_history);
    put_histories(w, &state.expression_history);
    put_texts(w, &state.import_packages);
    put_texts(w, &state.import_definitions);
    put_len(w, state.ambiguous.len());
    for (name, first, second) in &state.ambiguous {
        put_multiname(w, name);
        put_text(w, first);
        put_text(w, second);
    }
}

fn put_census(w: &mut Vec<u8>, census: &[abc::emitter::ClassCensus]) {
    put_len(w, census.len());
    for row in census {
        put_text(w, &row.dotted);
        w.push(u8::from(row.dynamic));
        put_opt_text(w, row.base.as_ref());
        w.push(u8::from(row.interface));
        put_texts(w, &row.iface_bases);
        let mut members: Vec<String> = row.members.iter().cloned().collect();
        members.sort();
        put_texts(w, &members);
    }
}

impl Reader<'_> {
    fn multiname(&mut self) -> Option<MultiName> {
        Some(MultiName {
            namespaces: self.texts()?,
            local: self.text()?,
        })
    }

    fn multinames(&mut self) -> Option<Vec<MultiName>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            out.push(self.multiname()?);
        }
        Some(out)
    }

    fn histories(&mut self) -> Option<Vec<(MultiName, String)>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            out.push((self.multiname()?, self.text()?));
        }
        Some(out)
    }

    fn resolve_state(&mut self) -> Option<UnitResolveState> {
        let inheritance = self.multinames()?;
        let namespaces = self.multinames()?;
        let types = self.multinames()?;
        let expressions = self.multinames()?;
        let inheritance_history = self.histories()?;
        let namespace_history = self.histories()?;
        let type_history = self.histories()?;
        let expression_history = self.histories()?;
        let import_packages = self.texts()?;
        let import_definitions = self.texts()?;
        let ambiguous_count = self.len()?;
        let mut ambiguous = Vec::with_capacity(ambiguous_count.min(1 << 16));
        for _ in 0..ambiguous_count {
            ambiguous.push((self.multiname()?, self.text()?, self.text()?));
        }
        Some(UnitResolveState {
            inheritance,
            namespaces,
            types,
            expressions,
            inheritance_history,
            namespace_history,
            type_history,
            expression_history,
            import_packages,
            import_definitions,
            ambiguous,
        })
    }

    fn census(&mut self) -> Option<Vec<abc::emitter::ClassCensus>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            out.push(abc::emitter::ClassCensus {
                dotted: self.text()?,
                dynamic: self.boolean()?,
                base: match self.u8()? {
                    0 => None,
                    1 => Some(self.text()?),
                    _ => return None,
                },
                interface: self.boolean()?,
                iface_bases: self.texts()?,
                members: self.texts()?.into_iter().collect(),
            });
        }
        Some(out)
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
        symbols: &SymbolTable,
        slot: CompilerSlot,
        compiler_name: &str,
    ) -> Option<bool> {
        let (key, content_hash) = self.parse_key(source, symbols, slot, compiler_name)?;
        let stored = std::fs::read(self.parsed_entry_path(key))
            .ok()
            .and_then(|bytes| ParsedPayload::decode(&bytes));
        if let Some((stored_key, stored_content, payload)) = stored
            && stored_key == key
            && stored_content == content_hash
        {
            payload.restore_parse1(unit);
            self.stats.parse_hits += 1;
            self.parse_pending.insert(
                source.name.clone(),
                ParsePending {
                    key,
                    content_hash,
                    restored: true,
                    payload: Some(payload),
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
    /// misses live) independently.
    pub(crate) fn has_parsed_entry(
        &self,
        source: &Source,
        symbols: &SymbolTable,
        slot: CompilerSlot,
        compiler_name: &str,
    ) -> bool {
        let Some((key, content_hash)) = self.parse_key(source, symbols, slot, compiler_name) else {
            return false;
        };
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
    pub(crate) fn finish_parse1(&mut self, source_name: &str, unit: &CompilationUnit) {
        if let Some(pending) = self.parse_pending.get_mut(source_name)
            && !pending.restored
        {
            pending.payload = Some(ParsedPayload::capture(unit));
        }
    }

    /// Persist a live-parsed unit's entry after successful
    /// `parse2` (context captured now), and drop its pending slot.
    pub(crate) fn finish_parse2(&mut self, source_name: &str, unit: &CompilationUnit) {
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
    }

    /// Parse key (slice 4): options/config hashes, dispatch and
    /// source identity, the slice-3 content fingerprint, the
    /// entry symbol table (the catalog `parse1` reads), and
    /// metadata-type probe existence over the probe path (the
    /// scrape gate adds those deps only when the catalog knows
    /// the name). Computed before any parsing, from disk only.
    fn parse_key(
        &self,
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
        hash.count(symbols_hash(symbols));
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
        Some((hash.finish(), content_hash))
    }
}
