//! Slice 23 dedup partitioning for
//! [`super::prepare_par::prepare_assets_parallel`]: pure
//! per-asset key+hash computation (fanned out on the cached
//! pool at large inputs, slice 27), then serial sorted
//! grouping with full-equality verification and
//! first-occurrence representatives.

use std::hash::{Hash, Hasher};

use super::types::{AssetKind, EmbedAsset};

/// Fast chunked hasher for dedup grouping (hash collisions are
/// verified by full equality before grouping, so the weak mix
/// only costs candidate comparisons, never correctness).
struct FastHasher(u64);

impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut buf = [0u8; 8];
            buf[..chunk.len()].copy_from_slice(chunk);
            let word = u64::from_le_bytes(buf);
            self.0 = (self.0 ^ word)
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .rotate_left(27);
        }
    }
}

/// The prepare-relevant inputs of one asset (the dedup key
/// core): every `AssetKind` field the transcode reads, minus
/// emit-time-only fields (`scale9`/`smoothing` wrappers, FXG
/// `text_wrappers`) and the font alias / class name, whose
/// effects are re-derived per occurrence at replay. FXG
/// `images` ride as a hash here; the grouping equality check
/// compares the real vectors.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum KindKey {
    Font {
        face_index: u32,
        unicode_range: Option<String>,
        full_charset: bool,
        define_font3: bool,
        passthrough: bool,
        declared_style: Option<(bool, bool)>,
    },
    Jpeg,
    Png {
        compress: bool,
        quality: Option<u8>,
    },
    Mp3,
    Svg,
    Pbj,
    Fxg {
        images_hash: u64,
        images_len: usize,
    },
    SwfSymbol {
        unique: usize,
    },
    Binary,
    WholeSwf,
}

fn kind_key(asset: &EmbedAsset, index: usize) -> KindKey {
    match &asset.kind {
        AssetKind::Font {
            face_index,
            unicode_range,
            full_charset,
            define_font3,
            define_font4_passthrough,
            declared_style,
            ..
        } => KindKey::Font {
            face_index: *face_index,
            unicode_range: unicode_range.clone(),
            full_charset: *full_charset,
            define_font3: *define_font3,
            passthrough: *define_font4_passthrough,
            declared_style: *declared_style,
        },
        AssetKind::Jpeg { .. } => KindKey::Jpeg,
        AssetKind::Png {
            compress, quality, ..
        } => KindKey::Png {
            compress: *compress,
            quality: *quality,
        },
        AssetKind::Mp3 => KindKey::Mp3,
        AssetKind::Svg => KindKey::Svg,
        AssetKind::Pbj => KindKey::Pbj,
        AssetKind::Fxg { images, .. } => {
            let mut hasher = FastHasher(0xCBF2_9CE4_8422_2325);
            for (source, bytes) in images {
                source.hash(&mut hasher);
                hasher.write_usize(bytes.len());
                hasher.write(bytes);
            }
            KindKey::Fxg {
                images_hash: hasher.finish(),
                images_len: images.len(),
            }
        }
        // Symbol extraction borrows the per-asset `SymbolSource`
        // buffer, so duplicates never share a prepared payload.
        AssetKind::SwfSymbol { .. } => KindKey::SwfSymbol { unique: index },
        AssetKind::Binary => KindKey::Binary,
        AssetKind::WholeSwf => KindKey::WholeSwf,
    }
}

fn fxg_images_eq(a: &EmbedAsset, b: &EmbedAsset) -> bool {
    match (&a.kind, &b.kind) {
        (AssetKind::Fxg { images: x, .. }, AssetKind::Fxg { images: y, .. }) => x == y,
        _ => true,
    }
}

fn asset_hash(asset: &EmbedAsset, key: &KindKey) -> u64 {
    let mut hasher = FastHasher(0xCBF2_9CE4_8422_2325);
    key.hash(&mut hasher);
    hasher.write_usize(asset.bytes.len());
    hasher.write(&asset.bytes);
    hasher.finish()
}

pub(super) struct Partition {
    /// Representative asset indices (first occurrence per group).
    pub(super) reps: Vec<usize>,
    /// Per asset: index into `reps`.
    pub(super) rep_of: Vec<usize>,
    /// Occurrences per representative (replay takes the payload
    /// on the last occurrence instead of cloning it).
    pub(super) rep_counts: Vec<usize>,
}

/// Below this many assets / staged bytes the serial key+hash
/// pass costs less than a pool dispatch, so partition stays
/// serial (slice 27 measurement: trivial-shape dispatch
/// overhead dominates).
const PAR_HASH_MIN_ASSETS: usize = 16;
const PAR_HASH_MIN_BYTES: usize = 1 << 20;

pub(super) fn partition(assets: &[EmbedAsset], pool: Option<&rayon::ThreadPool>) -> Partition {
    // Slice 27: key computation + full-content hashing fan out
    // on the cached pool for large inputs. The hash values and
    // keys are pure per asset (`asset_hash`/`kind_key` read only
    // the asset), so the sorted grouping below — full-equality
    // verification, first-occurrence representatives — is
    // bit-identical to the serial pass. Small inputs keep the
    // serial pass verbatim.
    let total_bytes = assets
        .iter()
        .fold(0usize, |acc, a| acc.saturating_add(a.bytes.len()));
    let parallel =
        pool.is_some() && assets.len() >= PAR_HASH_MIN_ASSETS && total_bytes >= PAR_HASH_MIN_BYTES;
    let hashed: Vec<(KindKey, u64)> = match (parallel, pool) {
        (true, Some(pool)) => pool.install(|| {
            use rayon::prelude::*;
            assets
                .par_iter()
                .enumerate()
                .map(|(i, a)| {
                    let key = kind_key(a, i);
                    let hash = asset_hash(a, &key);
                    (key, hash)
                })
                .collect()
        }),
        _ => assets
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let key = kind_key(a, i);
                let hash = asset_hash(a, &key);
                (key, hash)
            })
            .collect(),
    };
    let (keys, digests): (Vec<KindKey>, Vec<u64>) = hashed.into_iter().unzip();
    let mut tagged: Vec<(u64, usize)> = digests
        .into_iter()
        .enumerate()
        .map(|(i, hash)| (hash, i))
        .collect();
    tagged.sort_unstable();
    let same = |x: usize, y: usize| {
        keys[x] == keys[y]
            && assets[x].bytes == assets[y].bytes
            && fxg_images_eq(&assets[x], &assets[y])
    };
    let mut reps: Vec<usize> = Vec::new();
    let mut rep_counts: Vec<usize> = Vec::new();
    let mut rep_of = vec![usize::MAX; assets.len()];
    let mut pos_of = vec![usize::MAX; assets.len()];
    let mut i = 0;
    while i < tagged.len() {
        let hash = tagged[i].0;
        let mut j = i + 1;
        while j < tagged.len() && tagged[j].0 == hash {
            j += 1;
        }
        let mut group_reps: Vec<usize> = Vec::new();
        for &(_, idx) in &tagged[i..j] {
            if let Some(rep) = group_reps.iter().copied().find(|&r| same(r, idx)) {
                rep_of[idx] = pos_of[rep];
                rep_counts[pos_of[rep]] += 1;
            } else {
                pos_of[idx] = reps.len();
                rep_of[idx] = reps.len();
                reps.push(idx);
                rep_counts.push(1);
                group_reps.push(idx);
            }
        }
        i = j;
    }
    Partition {
        reps,
        rep_of,
        rep_counts,
    }
}
