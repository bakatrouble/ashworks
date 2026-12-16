//! Slice 23: parallel + dedup asset preparation for
//! [`super::prepare::prepare_assets_with_jobs`]. Representatives
//! (first occurrence per content+args key) transcode
//! concurrently on a cached pool; replay applies outcomes in
//! asset order (cloning payloads for duplicates, re-deriving
//! font name indices per occurrence), so prepared assets,
//! font names and the first error in asset order match the
//! serial loop exactly. The serial loop in `prepare.rs` is
//! the `jobs <= 1` path verbatim.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex};

use flex_media::{
    FontDatabase, SymbolSource, define_sound_data, extract_symbol_tags, fxg_to_swf_with_images,
    load_system_font_database, probe_mp3, svg_to_swf_with_fonts, svg_to_swf_with_fonts_db,
    transcode_jpeg, transcode_pbj,
};

use super::prepare::{
    PreparedAsset, PreparedAssets, clone_prepared, prepare_font_asset, prepare_png_asset,
};
use super::types::{AssetError, AssetKind, EmbedAsset, LinkError};

/// Process-wide rayon pool cache (mirrors the abc merge cache,
/// slice 15): cached by thread count, build failures uncached
/// (caller falls back to the serial loop).
pub(super) fn cached_pool(threads: usize) -> Option<Arc<rayon::ThreadPool>> {
    static POOLS: LazyLock<Mutex<HashMap<usize, Arc<rayon::ThreadPool>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    if let Ok(map) = POOLS.lock()
        && let Some(pool) = map.get(&threads)
    {
        return Some(Arc::clone(pool));
    }
    let pool = Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .ok()?,
    );
    if let Ok(mut map) = POOLS.lock() {
        map.insert(threads, Arc::clone(&pool));
    }
    Some(pool)
}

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

struct Partition {
    /// Representative asset indices (first occurrence per group).
    reps: Vec<usize>,
    /// Per asset: index into `reps`.
    rep_of: Vec<usize>,
}

fn partition(assets: &[EmbedAsset]) -> Partition {
    let keys: Vec<KindKey> = assets
        .iter()
        .enumerate()
        .map(|(i, a)| kind_key(a, i))
        .collect();
    let mut tagged: Vec<(u64, usize)> = assets
        .iter()
        .enumerate()
        .map(|(i, a)| (asset_hash(a, &keys[i]), i))
        .collect();
    tagged.sort_unstable();
    let same = |x: usize, y: usize| {
        keys[x] == keys[y]
            && assets[x].bytes == assets[y].bytes
            && fxg_images_eq(&assets[x], &assets[y])
    };
    let mut reps: Vec<usize> = Vec::new();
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
            } else {
                pos_of[idx] = reps.len();
                rep_of[idx] = reps.len();
                reps.push(idx);
                group_reps.push(idx);
            }
        }
        i = j;
    }
    Partition { reps, rep_of }
}

/// One asset's transcode, mirroring the serial loop's arms
/// (font name indices are placeholders here; replay fixes
/// them per occurrence).
fn prepare_one(a: &EmbedAsset, svg_db: Option<&FontDatabase>) -> Result<PreparedAsset, LinkError> {
    let asset_err = |asset: &EmbedAsset, message: String| {
        LinkError::Asset(AssetError::Transcode {
            class_name: asset.class_name.clone(),
            message,
        })
    };
    match &a.kind {
        AssetKind::Font { .. } => {
            let mut names = Vec::new();
            prepare_font_asset(a, &mut names, &asset_err)
        }
        AssetKind::Jpeg { .. } => {
            let asset = transcode_jpeg(&a.bytes).map_err(|e| asset_err(a, e.to_string()))?;
            Ok(PreparedAsset::Jpeg { asset })
        }
        AssetKind::Png { .. } => prepare_png_asset(a, &asset_err),
        AssetKind::Mp3 => {
            let (info, stripped) = probe_mp3(&a.bytes).map_err(|e| asset_err(a, e.to_string()))?;
            Ok(PreparedAsset::Mp3 {
                info,
                data: define_sound_data(stripped),
            })
        }
        AssetKind::Svg => {
            let build = match svg_db {
                Some(db) => svg_to_swf_with_fonts_db(&a.bytes, 0, 0, &[], db),
                None => svg_to_swf_with_fonts(&a.bytes, 0, 0, &[], true),
            }
            .map_err(|m| asset_err(a, m))?;
            Ok(PreparedAsset::Svg { build })
        }
        AssetKind::Pbj => {
            transcode_pbj(&a.bytes).map_err(|e| asset_err(a, e.to_string()))?;
            Ok(PreparedAsset::Binary)
        }
        AssetKind::Fxg { images, .. } => {
            let build = fxg_to_swf_with_images(&a.bytes, 0, images).map_err(|m| asset_err(a, m))?;
            Ok(PreparedAsset::Fxg { build })
        }
        AssetKind::SwfSymbol { symbol, scale9 } => {
            let source = SymbolSource::load(&a.bytes).map_err(|m| asset_err(a, m))?;
            extract_symbol_tags(&source, symbol, 1).map_err(|m| asset_err(a, m))?;
            Ok(PreparedAsset::SwfSymbol {
                source,
                symbol: symbol.clone(),
                scale9: *scale9,
            })
        }
        AssetKind::WholeSwf => Ok(PreparedAsset::WholeSwf),
        AssetKind::Binary => Ok(PreparedAsset::Binary),
    }
}

fn error_message(error: &LinkError) -> String {
    match error {
        LinkError::Asset(AssetError::Transcode { message, .. }) => message.clone(),
        other => other.to_string(),
    }
}

/// `DefineFont` tag name for one occurrence (`prepare_font_asset`
/// rule, re-derived at replay for duplicates).
fn font_tag_for(asset: &EmbedAsset) -> String {
    match &asset.kind {
        AssetKind::Font { alias, .. } => alias.clone().unwrap_or_else(|| asset.class_name.clone()),
        _ => asset.class_name.clone(),
    }
}

/// Parallel prepare over dedup representatives. `None` =
/// pool-build failure (caller takes the serial loop; nothing
/// observable happened).
pub(super) fn prepare_assets_parallel(
    assets: &[EmbedAsset],
    jobs: usize,
) -> Option<PreparedAssets> {
    let part = partition(assets);
    let pool = cached_pool(jobs.min(part.reps.len().max(1)))?;
    // One system-fontdb load shared by every SVG shard (the
    // serial loop reloads it per asset; see `svg/api.rs`).
    let svg_db = part
        .reps
        .iter()
        .any(|&ri| matches!(assets[ri].kind, AssetKind::Svg))
        .then(load_system_font_database);
    let mut outcomes: Vec<Option<Result<PreparedAsset, String>>> = pool.install(|| {
        use rayon::prelude::*;
        part.reps
            .par_iter()
            .map(|&ri| {
                Some(prepare_one(&assets[ri], svg_db.as_ref()).map_err(|e| error_message(&e)))
            })
            .collect()
    });
    Some(replay(assets, &part, &mut outcomes))
}

fn replay(
    assets: &[EmbedAsset],
    part: &Partition,
    outcomes: &mut [Option<Result<PreparedAsset, String>>],
) -> PreparedAssets {
    let mut prepared = Vec::with_capacity(assets.len());
    let mut font_names: Vec<String> = Vec::new();
    for (i, asset) in assets.iter().enumerate() {
        let rep = part.rep_of[i];
        let missing = || asset_error(asset, "internal: representative outcome missing".into());
        let mut payload = if matches!(asset.kind, AssetKind::SwfSymbol { .. }) {
            match outcomes[rep].take() {
                Some(Ok(payload)) => payload,
                Some(Err(message)) => return Err(asset_error(asset, message)),
                None => return Err(missing()),
            }
        } else {
            match outcomes[rep].as_ref() {
                Some(Ok(payload)) => clone_prepared(payload),
                Some(Err(message)) => return Err(asset_error(asset, message.clone())),
                None => return Err(missing()),
            }
        };
        if let PreparedAsset::Font { name_index, .. } = &mut payload {
            font_names.push(font_tag_for(asset));
            *name_index = font_names.len() - 1;
        }
        prepared.push(payload);
    }
    Ok((prepared, font_names))
}

fn asset_error(asset: &EmbedAsset, message: String) -> LinkError {
    LinkError::Asset(AssetError::Transcode {
        class_name: asset.class_name.clone(),
        message,
    })
}
