//! Slice 23: parallel + dedup asset preparation for
//! [`super::prepare::prepare_assets_with_jobs`]. Representatives
//! (first occurrence per content+args key) transcode
//! concurrently on a cached pool; replay applies outcomes in
//! asset order (sharing `Arc` payloads for duplicates and
//! taking the last occurrence's, re-deriving font name
//! indices per occurrence), so prepared assets,
//! font names and the first error in asset order match the
//! serial loop exactly. The serial loop in `prepare.rs` is
//! the `jobs <= 1` path verbatim.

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

/// Run `f` on one spawned std worker thread and join it
/// (FLEX-253): the sequential fallback for the prepare/emit
/// parallel seams, so sequential execution runs in the same
/// environment as the pool path (`cached_pool` sets no
/// `stack_size`, so the std spawned-thread default stack
/// matches the rayon worker default). Worker panics resume
/// on the caller via `resume_unwind`. A failed spawn panics
/// per `thread::scope` semantics.
pub(super) fn run_on_worker<F, R>(f: F) -> R
where
    F: FnOnce() -> R + Send,
    R: Send,
{
    std::thread::scope(|scope| {
        let handle = scope.spawn(f);
        match handle.join() {
            Ok(value) => value,
            Err(payload) => std::panic::resume_unwind(payload),
        }
    })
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

/// Parallel prepare over dedup representatives. `None` =
/// pool-build failure (caller takes the serial loop; nothing
/// observable happened).
pub(super) fn prepare_assets_parallel(
    assets: &[EmbedAsset],
    jobs: usize,
) -> Option<PreparedAssets> {
    let pool = cached_pool(jobs.min(assets.len().max(1)))?;
    // Slice 27: the one shared system-fontdb load (slice 23)
    // runs on a side thread overlapped with partitioning
    // (hashing is file/CPU work on the pool; the load is a
    // filesystem scan). Semantics unchanged: still loaded
    // fresh per call, shared by every SVG representative, and
    // joined before any SVG transcode reads it. Spawn failure
    // falls back to ordering the load after partitioning.
    let db_thread = if assets.iter().any(|a| matches!(a.kind, AssetKind::Svg)) {
        std::thread::Builder::new()
            .name("svg-fontdb-load".to_string())
            .spawn(load_system_font_database)
            .ok()
    } else {
        None
    };
    let part = partition(assets, Some(pool.as_ref()));
    let needs_db = part
        .reps
        .iter()
        .any(|&ri| matches!(assets[ri].kind, AssetKind::Svg));
    let loaded = db_thread.and_then(|handle| handle.join().ok());
    let svg_db = loaded.or_else(|| needs_db.then(load_system_font_database));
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
