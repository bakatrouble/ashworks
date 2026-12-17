//! Cache entry binary codec (format v4; v3 lacked
//! `licensed_class_reqs`, v2 lacked the post-generate census,
//! v1 lacked recorded generate probes, slice 10): 8-byte magic, version
//! `u32`, key/content/signature hashes, then length-framed fields
//! in a fixed order. Any mismatch (magic, version, truncation,
//! trailing bytes) decodes to `None` - a cache miss, mirroring the
//! reference's obsolete-cache full-rebuild path
//! (`PersistenceStore.java:1015-1021` version gate).

use crate::cache_payload::{UnitPayload, kind_code, kind_from_code};
use crate::{UnitAsset, UnitEmbed, UnitEmbedClass, UnitImage};

impl UnitPayload {
    pub(crate) fn encode(&self, key: u64, content_hash: u64, signature: u64) -> Vec<u8> {
        let mut w = Vec::new();
        w.extend_from_slice(MAGIC);
        w.extend_from_slice(&CACHE_VERSION.to_le_bytes());
        for value in [key, content_hash, signature] {
            w.extend_from_slice(&value.to_le_bytes());
        }
        put_bytes(&mut w, &self.bytes);
        put_opt_text(&mut w, self.generated_text.as_ref());
        put_texts(&mut w, &self.diagnostics);
        put_pairs(&mut w, &self.context_attrs);
        w.push(u8::from(self.has_asc_context));
        put_texts(&mut w, &self.definitions);
        put_pairs(&mut w, &self.defined_classes);
        put_texts(&mut w, &self.dependencies);
        put_texts(&mut w, &self.dependency_kinds);
        put_texts(&mut w, &self.referenced_names);
        put_texts(&mut w, &self.placeholders);
        w.push(u8::from(self.interface_first_dep));
        put_texts(&mut w, &self.implements_interfaces);
        w.extend_from_slice(&self.implements_entry_ordinal.to_le_bytes());
        put_texts(&mut w, &self.mixins);
        put_texts(&mut w, &self.extra_classes);
        put_pairs(&mut w, &self.licensed_class_reqs);
        put_texts(&mut w, &self.resource_bundle_history);
        put_texts(&mut w, &self.resource_bundles);
        put_embeds(&mut w, &self.embeds);
        put_embed_classes(&mut w, &self.embed_classes);
        put_assets(&mut w, &self.assets);
        crate::cache_mxml_codec::put_parse_probes(&mut w, &self.probes);
        crate::cache_parse_codec::put_census(&mut w, &self.census);
        w
    }

    #[allow(
        clippy::cognitive_complexity,
        reason = "one linear field sequence in wire order; splitting would obscure the format"
    )]
    pub(crate) fn decode(bytes: &[u8]) -> Option<(u64, u64, u64, Self)> {
        let mut r = Reader { bytes, pos: 0 };
        if r.take(MAGIC.len())? != MAGIC {
            return None;
        }
        if r.u32()? != CACHE_VERSION {
            return None;
        }
        let key = r.u64()?;
        let content_hash = r.u64()?;
        let signature = r.u64()?;
        let payload = UnitPayload {
            bytes: r.bytes()?.to_vec(),
            generated_text: match r.u8()? {
                0 => None,
                1 => Some(r.text()?),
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
            placeholders: r.texts()?,
            interface_first_dep: r.boolean()?,
            implements_interfaces: r.texts()?,
            implements_entry_ordinal: r.u64()?,
            mixins: r.texts()?,
            extra_classes: r.texts()?,
            licensed_class_reqs: r.pairs()?,
            resource_bundle_history: r.texts()?,
            resource_bundles: r.texts()?,
            embeds: r.embeds()?,
            embed_classes: r.embed_classes()?,
            assets: r.assets()?,
            probes: r.parse_probes()?,
            census: r.census()?,
        };
        if r.pos != bytes.len() {
            return None;
        }
        Some((key, content_hash, signature, payload))
    }
}

/// Cache file magic + format version (the port's
/// `major_version`/`minor_version` pair, `PersistenceStore.java:78-79`).
const MAGIC: &[u8; 8] = b"FLXCACHE";
const CACHE_VERSION: u32 = 4;

/// Analyze-entry magic (slice 5): same field framing as parsed
/// entries, distinct magic so the two never cross-decode.
pub(crate) const ANALYZE_MAGIC: &[u8; 8] = b"FLXANLYZ";

impl crate::cache_payload::ParsedPayload {
    pub(crate) fn encode_analyze(&self, key: u64, content_hash: u64) -> Vec<u8> {
        self.encode_with(*ANALYZE_MAGIC, key, content_hash)
    }

    pub(crate) fn decode_analyze(bytes: &[u8]) -> Option<(u64, u64, Self)> {
        Self::decode_with(*ANALYZE_MAGIC, bytes)
    }
}

pub(crate) fn put_len(w: &mut Vec<u8>, len: usize) {
    w.extend_from_slice(&u64::try_from(len).unwrap_or(u64::MAX).to_le_bytes());
}

pub(crate) fn put_bytes(w: &mut Vec<u8>, bytes: &[u8]) {
    put_len(w, bytes.len());
    w.extend_from_slice(bytes);
}

pub(crate) fn put_text(w: &mut Vec<u8>, text: &str) {
    put_bytes(w, text.as_bytes());
}

pub(crate) fn put_opt_text(w: &mut Vec<u8>, value: Option<&String>) {
    match value {
        Some(text) => {
            w.push(1);
            put_text(w, text);
        }
        None => w.push(0),
    }
}

pub(crate) fn put_texts(w: &mut Vec<u8>, values: &[String]) {
    put_len(w, values.len());
    for value in values {
        put_text(w, value);
    }
}

pub(crate) fn put_pairs(w: &mut Vec<u8>, values: &[(String, String)]) {
    put_len(w, values.len());
    for (first, second) in values {
        put_text(w, first);
        put_text(w, second);
    }
}

pub(crate) fn put_embeds(w: &mut Vec<u8>, embeds: &[UnitEmbed]) {
    put_len(w, embeds.len());
    for embed in embeds {
        put_text(w, &embed.class_name);
        put_pairs(w, &embed.args);
    }
}

pub(crate) fn put_embed_classes(w: &mut Vec<u8>, classes: &[UnitEmbedClass]) {
    put_len(w, classes.len());
    for class in classes {
        w.push(kind_code(class.kind));
        put_text(w, &class.qname);
        put_text(w, &class.code);
    }
}

pub(crate) fn put_assets(w: &mut Vec<u8>, assets: &[UnitAsset]) {
    put_len(w, assets.len());
    for asset in assets {
        put_text(w, &asset.class_name);
        put_text(w, &asset.mime);
        put_bytes(w, &asset.bytes);
        put_len(w, asset.images.len());
        for image in &asset.images {
            put_text(w, &image.source);
            put_bytes(w, &image.bytes);
        }
    }
}

pub(crate) struct Reader<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) pos: usize,
}

impl Reader<'_> {
    pub(crate) fn take(&mut self, len: usize) -> Option<&[u8]> {
        let end = self.pos.checked_add(len)?;
        let slice = self.bytes.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    pub(crate) fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    pub(crate) fn boolean(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    pub(crate) fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    pub(crate) fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    pub(crate) fn len(&mut self) -> Option<usize> {
        usize::try_from(self.u64()?).ok()
    }

    pub(crate) fn bytes(&mut self) -> Option<&[u8]> {
        let len = self.len()?;
        self.take(len)
    }

    pub(crate) fn text(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?.to_vec()).ok()
    }

    pub(crate) fn texts(&mut self) -> Option<Vec<String>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            out.push(self.text()?);
        }
        Some(out)
    }

    pub(crate) fn pairs(&mut self) -> Option<Vec<(String, String)>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            out.push((self.text()?, self.text()?));
        }
        Some(out)
    }

    pub(crate) fn embeds(&mut self) -> Option<Vec<UnitEmbed>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            out.push(UnitEmbed {
                class_name: self.text()?,
                args: self.pairs()?,
            });
        }
        Some(out)
    }

    pub(crate) fn embed_classes(&mut self) -> Option<Vec<UnitEmbedClass>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            out.push(UnitEmbedClass {
                kind: kind_from_code(self.u8()?)?,
                qname: self.text()?,
                code: self.text()?,
            });
        }
        Some(out)
    }

    pub(crate) fn assets(&mut self) -> Option<Vec<UnitAsset>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            let class_name = self.text()?;
            let mime = self.text()?;
            let bytes = self.bytes()?.to_vec();
            let image_count = self.len()?;
            let mut images = Vec::with_capacity(image_count.min(1 << 16));
            for _ in 0..image_count {
                images.push(UnitImage {
                    source: self.text()?,
                    bytes: self.bytes()?.to_vec(),
                });
            }
            out.push(UnitAsset {
                class_name,
                mime,
                bytes,
                images,
            });
        }
        Some(out)
    }
}
