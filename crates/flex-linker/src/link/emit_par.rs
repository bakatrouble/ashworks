//! Slice 24: parallel font-glyph precompute for
//! [`super::emit::emit_asset_tags`] (see
//! [`emit_asset_tags_with_jobs`]), plus the `SwfSymbol`
//! emission arm moved here for the layout cap. Font glyph
//! conversion (`to_swf_font`) is the emit loop's only
//! expensive pure per-asset step: it depends solely on the
//! glyph set, tag name and version, never on character-id
//! allocation. Everything stateful — id assignment, sink
//! append order, exports truncation — stays in the serial
//! loop in `emit.rs`, so emitted tags are byte-identical
//! at every `jobs` value. `SwfSymbol` extraction (which
//! renumbers from the live id base) and the sprite arms
//! stay serial by construction.

use flex_media::{SymbolSource, extract_symbol_tags, to_swf_font};

use super::emit::{EmitSinks, emit_asset_tags_inner};
use super::prepare::PreparedAsset;
use super::types::{EmbedAsset, LinkError};

/// [`super::emit::emit_asset_tags`] with a worker cap for
/// font glyph conversion (slice 24): at `jobs > 1` each
/// `Font` asset's `to_swf_font` outcome precomputes
/// concurrently on the shared prepare pool cache (indexed
/// collect), then the serial loop stamps ids and applies
/// every arm in asset order exactly as serial (first
/// error in asset order). Versions outside `{2, 3}` are
/// not precomputed (serial conversion keeps its assert
/// at the same point). `jobs <= 1` and pool-build failures
/// precompute on one spawned worker (FLEX-253); font-less
/// inputs take the exact serial loop (zero conversion work).
#[allow(
    clippy::too_many_arguments,
    reason = "positional tag-emission plumbing mirrors emit_asset_tags"
)]
pub fn emit_asset_tags_with_jobs<'a>(
    prepared: &'a [PreparedAsset],
    assets: &'a [EmbedAsset],
    font_names: &'a [String],
    tags: &mut Vec<swf::Tag<'a>>,
    bindings: &mut Vec<(u16, Option<usize>)>,
    exports: &mut Vec<(u16, String)>,
    grids: &mut Vec<(u16, swf::Rectangle<swf::Twips>)>,
    licenses: &mut Vec<(u16, swf::Tag<'a>)>,
    extra_symbols: &mut Vec<(u16, String, usize)>,
    next_id: &mut u16,
    jobs: usize,
) -> Result<(), LinkError> {
    let font_count = prepared
        .iter()
        .filter(|p| matches!(p, PreparedAsset::Font { .. }))
        .count();
    if font_count > 0 {
        // FLEX-253: glyph conversion always precomputes —
        // on the pool at `jobs > 1`, otherwise on one spawned
        // worker (never inline in the emit loop). Font-less
        // inputs skip precompute entirely (zero work).
        let pool = if jobs > 1 {
            super::prepare_par::cached_pool(jobs.min(font_count))
        } else {
            None
        };
        let convert_one = |prep: &PreparedAsset| match prep {
            PreparedAsset::Font {
                set,
                version,
                name_index,
                ..
            } if *version == 2 || *version == 3 => Some(to_swf_font(
                set,
                swf::SwfStr::from_utf8_str(&font_names[*name_index]),
                *version,
            )),
            _ => None,
        };
        let mut precomputed: Vec<Option<swf::Font<'a>>> = match pool {
            Some(pool) => {
                use rayon::prelude::*;
                pool.install(|| prepared.par_iter().map(&convert_one).collect())
            }
            None => {
                super::prepare_par::run_on_worker(|| prepared.iter().map(&convert_one).collect())
            }
        };
        return emit_asset_tags_inner(
            prepared,
            assets,
            font_names,
            tags,
            bindings,
            exports,
            grids,
            licenses,
            extra_symbols,
            next_id,
            Some(&mut precomputed),
        );
    }
    emit_asset_tags_inner(
        prepared,
        assets,
        font_names,
        tags,
        bindings,
        exports,
        grids,
        licenses,
        extra_symbols,
        next_id,
        None,
    )
}

/// Emit one `SwfSymbol` asset's tags (contiguous id run per symbol).
pub(super) fn emit_swf_symbol_tags<'a>(
    source: &'a SymbolSource,
    symbol: &str,
    scale9: Option<(f32, f32, f32, f32)>,
    asset_index: usize,
    asset_err: &dyn Fn(usize, String) -> LinkError,
    sinks: &mut EmitSinks<'_, 'a>,
) -> Result<(), LinkError> {
    let extracted = extract_symbol_tags(source, symbol, *sinks.next_id)
        .map_err(|m| asset_err(asset_index, m))?;
    let count = extracted.tags.len();
    let top = extracted.top_id;
    let name = extracted.export_name.clone();
    for tag in extracted.tags {
        sinks.tags.push(tag);
    }
    *sinks.next_id = sinks
        .next_id
        .checked_add(
            u16::try_from(count)
                .map_err(|_| asset_err(asset_index, "character id overflow".to_string()))?,
        )
        .ok_or_else(|| asset_err(asset_index, "character id overflow".to_string()))?;
    sinks.bindings.push((top, Some(asset_index)));
    sinks.exports.push((top, name));
    // `defineScalingGrid`: grid rides `visitAfter` the sprite.
    if let Some((top_y, left, bottom, right)) = scale9 {
        sinks.grids.push((
            top,
            swf::Rectangle {
                x_min: swf::Twips::from_pixels(f64::from(left)),
                x_max: swf::Twips::from_pixels(f64::from(right)),
                y_min: swf::Twips::from_pixels(f64::from(top_y)),
                y_max: swf::Twips::from_pixels(f64::from(bottom)),
            },
        ));
    }
    Ok(())
}

/// Emit one `DefineFont4` (CFF passthrough; asset slices come from the
/// caller, so they outlive `write_swf` without any local owner).
pub(super) fn emit_font4_tags<'a>(
    set_is_bold: bool,
    set_is_italic: bool,
    cff: &'a [u8],
    class_name: &'a str,
    asset_index: usize,
    sinks: &mut EmitSinks<'_, 'a>,
) {
    let id = *sinks.next_id;
    *sinks.next_id += 1;
    let name = swf::SwfStr::from_utf8_str(class_name);
    sinks.tags.push(swf::Tag::DefineFont4(swf::Font4 {
        id,
        is_italic: set_is_italic,
        is_bold: set_is_bold,
        name,
        data: Some(cff),
    }));
    sinks.bindings.push((id, Some(asset_index)));
}

/// Record one bitmap asset's bindings/exports plus its sprite grid when
/// the asset needed a smoothing/scale-9 sprite shell.
pub(super) fn emit_bitmap_binding(
    wrapped: Option<(u16, Option<swf::Rectangle<swf::Twips>>)>,
    id: u16,
    asset_index: usize,
    export_name: &dyn Fn(Option<&str>) -> String,
    sinks: &mut EmitSinks<'_, '_>,
) {
    let top = wrapped.map_or(id, |(sprite, _)| sprite);
    if let Some((sprite, Some(rect))) = wrapped {
        sinks.grids.push((sprite, rect));
    }
    sinks.bindings.push((top, Some(asset_index)));
    sinks.exports.push((top, export_name(None)));
}
