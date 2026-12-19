//! Slice 23: parallel + dedup asset preparation for
//! [`super::prepare::prepare_assets_with_jobs`]. Representatives
//! (first occurrence per content+args key) transcode
//! concurrently on the resolved cached pool at every `jobs`
//! (`1` = pool of one worker; FLEX-253: always pool, never
//! inline); replay applies outcomes in asset order (sharing
//! `Arc` payloads for duplicates and taking the last
//! occurrence's, re-deriving font name indices per
//! occurrence), so prepared assets, font names and the first
//! error in asset order are identical at every thread count.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use flex_media::{
    FontDatabase, SymbolSource, define_sound_data, extract_symbol_tags, fxg_to_swf_with_images,
    load_system_font_database, probe_mp3, svg_to_swf_with_fonts, svg_to_swf_with_fonts_db,
    transcode_jpeg, transcode_pbj,
};

use super::prepare::{
    PreparedAsset, PreparedAssets, clone_prepared, prepare_font_asset, prepare_png_asset,
};
use super::prepare_partition::{Partition, partition};
use super::types::{AssetError, AssetKind, EmbedAsset, LinkError};

/// Process-wide rayon pool cache (mirrors the abc merge cache,
/// slice 15): cached by thread count. Build failure panics
/// immediately — no retry, no fallback, no inline (FLEX-253).
#[expect(
    clippy::expect_used,
    reason = "FLEX-253: pool build failure is a hard internal error, never a retry or inline fallback"
)]
pub(super) fn cached_pool(threads: usize) -> Arc<rayon::ThreadPool> {
    static POOLS: LazyLock<Mutex<HashMap<usize, Arc<rayon::ThreadPool>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    if let Ok(map) = POOLS.lock()
        && let Some(pool) = map.get(&threads)
    {
        return Arc::clone(pool);
    }
    let pool = Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("FLEX-253: thread pool build failed; refusing inline fallback"),
    );
    if let Ok(mut map) = POOLS.lock() {
        map.insert(threads, Arc::clone(&pool));
    }
    pool
}

/// Resolve the pool for a seam (`jobs == 0` = rayon default;
/// otherwise `jobs` capped at the item count, minimum 1).
pub(super) fn resolve_pool(jobs: usize, len: usize) -> Arc<rayon::ThreadPool> {
    let threads = if jobs == 0 { 0 } else { jobs.min(len.max(1)) };
    cached_pool(threads)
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
            Ok(PreparedAsset::Jpeg {
                asset: Arc::new(asset),
            })
        }
        AssetKind::Png { .. } => prepare_png_asset(a, &asset_err),
        AssetKind::Mp3 => {
            let (info, stripped) = probe_mp3(&a.bytes).map_err(|e| asset_err(a, e.to_string()))?;
            Ok(PreparedAsset::Mp3 {
                info: Arc::new(info),
                data: Arc::new(define_sound_data(stripped)),
            })
        }
        AssetKind::Svg => {
            let build = match svg_db {
                Some(db) => svg_to_swf_with_fonts_db(&a.bytes, 0, 0, &[], db),
                None => svg_to_swf_with_fonts(&a.bytes, 0, 0, &[], true),
            }
            .map_err(|m| asset_err(a, m))?;
            Ok(PreparedAsset::Svg {
                build: Arc::new(build),
            })
        }
        AssetKind::Pbj => {
            transcode_pbj(&a.bytes).map_err(|e| asset_err(a, e.to_string()))?;
            Ok(PreparedAsset::Binary)
        }
        AssetKind::Fxg { images, .. } => {
            let build = fxg_to_swf_with_images(&a.bytes, 0, images).map_err(|m| asset_err(a, m))?;
            Ok(PreparedAsset::Fxg {
                build: Arc::new(build),
            })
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

/// Parallel prepare over dedup representatives on the
/// resolved pool (every `jobs`, FLEX-253).
pub(super) fn prepare_assets_parallel(assets: &[EmbedAsset], jobs: usize) -> PreparedAssets {
    let pool = resolve_pool(jobs, assets.len());
    // Slice 27: the one shared system-fontdb load (slice 23)
    // runs as a task on the same pool, overlapped with
    // partitioning (hashing is file/CPU work on the pool; the
    // load is a filesystem scan). Semantics unchanged: still
    // loaded fresh per call, shared by every SVG
    // representative, and joined (channel recv) before any
    // SVG transcode reads it — pool executor only, never a
    // lone spawned thread (FLEX-253).
    let db_rx = if assets.iter().any(|a| matches!(a.kind, AssetKind::Svg)) {
        let (tx, rx) = std::sync::mpsc::channel();
        pool.spawn(move || {
            let _ = tx.send(load_system_font_database());
        });
        Some(rx)
    } else {
        None
    };
    let part = partition(assets, Some(pool.as_ref()));
    let needs_db = part
        .reps
        .iter()
        .any(|&ri| matches!(assets[ri].kind, AssetKind::Svg));
    let svg_db = db_rx.map(|rx| {
        rx.recv().unwrap_or_else(|_| {
            panic!("FLEX-253: fontdb load task failed; refusing inline fallback")
        })
    });
    debug_assert!(!needs_db || svg_db.is_some());
    let mut outcomes: Vec<Option<Result<PreparedAsset, String>>> = pool.install(|| {
        use rayon::prelude::*;
        part.reps
            .par_iter()
            .map(|&ri| {
                Some(prepare_one(&assets[ri], svg_db.as_ref()).map_err(|e| error_message(&e)))
            })
            .collect()
    });
    replay(assets, &part, &mut outcomes)
}

fn replay(
    assets: &[EmbedAsset],
    part: &Partition,
    outcomes: &mut [Option<Result<PreparedAsset, String>>],
) -> PreparedAssets {
    let mut prepared = Vec::with_capacity(assets.len());
    let mut font_names: Vec<String> = Vec::new();
    // Slice 27: the last occurrence of each representative
    // *takes* the outcome payload instead of cloning it (for
    // singletons that is the only occurrence, so no payload is
    // ever cloned; `SwfSymbol` representatives are unique and
    // always take). Earlier duplicates share the payload via
    // the `Arc` payloads in `clone_prepared`, so replay is
    // refcount bumps, not deep copies.
    let mut remaining = part.rep_counts.clone();
    for (i, asset) in assets.iter().enumerate() {
        let rep = part.rep_of[i];
        remaining[rep] -= 1;
        let last = remaining[rep] == 0;
        let missing = || asset_error(asset, "internal: representative outcome missing".into());
        let mut payload = if last || matches!(asset.kind, AssetKind::SwfSymbol { .. }) {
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
