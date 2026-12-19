//! Cache entry binary codec: a fixed header plus a
//! serde/postcard body plus a trailing integrity hash.
//!
//! Layout: `magic[8] | version u32 LE | postcard envelope |
//! checksum u64 LE`, where the checksum is the stable FNV-1a
//! `Hash64` over every preceding byte. The magic differs per
//! entry kind (generate / parsed / analyzed) so entries never
//! cross-decode; the version gates this serde format as a whole.
//! Any mismatch — wrong magic or version (including every
//! pre-serde hand-written entry), a corrupted or truncated body,
//! trailing bytes, or a checksum mismatch — decodes to `None`,
//! i.e. a cache miss that recompiles and re-stores. Decode never
//! panics on untrusted entry bytes: header and checksum checks
//! run before any deserialization, and serde's visitors cap
//! container pre-allocation (1 MiB per container), so a corrupt
//! length claim errors at end-of-input instead of allocating.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::cache_hash::Hash64;
use crate::cache_payload::{ParsedPayload, UnitPayload};

/// Format version in the entry header; bump on any layout or
/// envelope change. Mismatches decode to a miss. (v2: FLEX-295 S5
/// typed unit metadata — `Dependency`/`QName`/`Symbol` payloads
/// replace the parallel string vectors. v3: `Definition` list
/// payloads replace the per-list definition vectors. v4:
/// `LicensedClassReq`/`QName` asset payloads. v5:
/// `GeneratedArtifact` state replaces bytes/text/kind fields. v6:
/// seeded-symbol payloads keyed by `QName`. v7: probe targets
/// typed (`ProbeTarget`).)
const FORMAT_VERSION: u32 = 7;

/// Generate-entry magic (post-`generate` payloads).
const GENERATE_MAGIC: &[u8; 8] = b"FLXGEN01";
/// Parsed-entry magic (post-`parse1`/`parse2` deltas).
const PARSE_MAGIC: &[u8; 8] = b"FLXPAR01";
/// Analyzed-entry magic (post-`analyze4` deltas); same payload
/// shape as parsed entries, distinct magic so the two never
/// cross-decode.
const ANALYZE_MAGIC: &[u8; 8] = b"FLXANL01";

/// Header (`magic + version`) plus checksum lengths.
const HEADER_LEN: usize = 8 + 4;
const CHECKSUM_LEN: usize = 8;

/// Postcard envelope for a generate entry: the pending key
/// hashes ride beside the payload so a hit can verify them
/// against the freshly computed key before replaying.
#[derive(Serialize, Deserialize)]
struct GenerateEnvelope {
    key: u64,
    content_hash: u64,
    signature_hash: u64,
    payload: UnitPayload,
}

/// Postcard envelope for a parsed/analyzed entry.
#[derive(Serialize, Deserialize)]
struct ParsedEnvelope {
    key: u64,
    content_hash: u64,
    payload: ParsedPayload,
}

fn entry_checksum(bytes: &[u8]) -> u64 {
    let mut hash = Hash64::new("flex-cache-entry-v1");
    hash.feed(bytes);
    hash.finish()
}

/// Encode one entry: header, postcard body, trailing checksum.
/// An encode failure (unreachable for these plain-data payloads)
/// yields an empty entry, which decodes to a miss and heals on
/// the next store — never a partial or panicking write.
fn encode_entry<T: Serialize>(magic: [u8; 8], envelope: &T) -> Vec<u8> {
    let Ok(mut body) = postcard::to_allocvec(envelope) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(HEADER_LEN + body.len() + CHECKSUM_LEN);
    out.extend_from_slice(&magic);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    out.append(&mut body);
    let checksum = entry_checksum(&out);
    out.extend_from_slice(&checksum.to_le_bytes());
    out
}

/// Decode one entry of `magic`'s kind. `None` on any header,
/// checksum, framing, or deserialization failure.
fn decode_entry<T: DeserializeOwned>(magic: [u8; 8], bytes: &[u8]) -> Option<T> {
    if bytes.len() < HEADER_LEN + CHECKSUM_LEN {
        return None;
    }
    if bytes.get(..8)? != magic || bytes.get(8..HEADER_LEN)? != FORMAT_VERSION.to_le_bytes() {
        return None;
    }
    let (signed, checksum_bytes) = bytes.split_at(bytes.len() - CHECKSUM_LEN);
    let stored: [u8; CHECKSUM_LEN] = checksum_bytes.try_into().ok()?;
    if entry_checksum(signed) != u64::from_le_bytes(stored) {
        return None;
    }
    let body = signed.get(HEADER_LEN..)?;
    let (value, rest) = postcard::take_from_bytes::<T>(body).ok()?;
    if !rest.is_empty() {
        return None;
    }
    Some(value)
}

impl UnitPayload {
    /// Encode under `key`, carrying the content/signature hashes
    /// a hit must match (see `cache_store`).
    pub(crate) fn encode(&self, key: u64, content_hash: u64, signature: u64) -> Vec<u8> {
        encode_entry(
            *GENERATE_MAGIC,
            &GenerateEnvelope {
                key,
                content_hash,
                signature_hash: signature,
                payload: self.clone(),
            },
        )
    }

    /// Decode a generate entry, returning its header hashes and
    /// payload; `None` decodes to a miss.
    pub(crate) fn decode(bytes: &[u8]) -> Option<(u64, u64, u64, Self)> {
        let envelope: GenerateEnvelope = decode_entry(*GENERATE_MAGIC, bytes)?;
        Some((
            envelope.key,
            envelope.content_hash,
            envelope.signature_hash,
            envelope.payload,
        ))
    }
}

impl ParsedPayload {
    /// Encode a parsed entry under `key`.
    pub(crate) fn encode(&self, key: u64, content_hash: u64) -> Vec<u8> {
        encode_entry(
            *PARSE_MAGIC,
            &ParsedEnvelope {
                key,
                content_hash,
                payload: self.clone(),
            },
        )
    }

    /// Decode a parsed entry; `None` decodes to a miss.
    pub(crate) fn decode(bytes: &[u8]) -> Option<(u64, u64, Self)> {
        let envelope: ParsedEnvelope = decode_entry(*PARSE_MAGIC, bytes)?;
        Some((envelope.key, envelope.content_hash, envelope.payload))
    }

    /// Encode an analyzed entry under `key`.
    pub(crate) fn encode_analyze(&self, key: u64, content_hash: u64) -> Vec<u8> {
        encode_entry(
            *ANALYZE_MAGIC,
            &ParsedEnvelope {
                key,
                content_hash,
                payload: self.clone(),
            },
        )
    }

    /// Decode an analyzed entry; `None` decodes to a miss.
    pub(crate) fn decode_analyze(bytes: &[u8]) -> Option<(u64, u64, Self)> {
        let envelope: ParsedEnvelope = decode_entry(*ANALYZE_MAGIC, bytes)?;
        Some((envelope.key, envelope.content_hash, envelope.payload))
    }
}
