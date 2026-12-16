//! XFL authored instance attributes with shared conversion
//! tables: `blendMode` (PlaceObject placements and button
//! records) and `cacheAsBitmap` (placements).

use flex_xfl::TimelineElement;

/// Authored `blendMode` converted for placement: absent (no
/// authored attribute), a SWF blend mode, or gated (the
/// timeline must not lower).
pub(crate) enum AuthoredBlend {
    Absent,
    Blend(swf::BlendMode),
    Gated,
}

/// Authored `blendMode` attribute converted per the FXG
/// `BlendMode` ordinal table (`BlendMode.java:26-45`:
/// normal=0/1, layer=2, multiply=3, screen=4, lighten=5,
/// darken=6, difference=7, add=8, subtract=9, invert=10,
/// alpha=11, erase=12, overlay=13, hardlight=14), which is the
/// SWF `PlaceObject3` blend byte numbering.
///
/// Values without a SWF byte (FXG 2.0 PixelBender modes,
/// `BlendMode.java:47-58`; `auto`, `BlendMode.java:60-63`) and
/// unknown spellings are `Gated`. `normal` maps to
/// `Blend(Normal)` rather than an omitted field so a span
/// leaving a blended keyframe emits a clearing placement;
/// bytes 0 and 1 both decode as normal so the spelling is
/// behaviorally free.
pub(crate) fn authored_blend_mode(element: &TimelineElement) -> AuthoredBlend {
    match element.raw_attrs.get("blendMode").map(String::as_str) {
        None => AuthoredBlend::Absent,
        Some("normal") => AuthoredBlend::Blend(swf::BlendMode::Normal),
        Some("layer") => AuthoredBlend::Blend(swf::BlendMode::Layer),
        Some("multiply") => AuthoredBlend::Blend(swf::BlendMode::Multiply),
        Some("screen") => AuthoredBlend::Blend(swf::BlendMode::Screen),
        Some("lighten") => AuthoredBlend::Blend(swf::BlendMode::Lighten),
        Some("darken") => AuthoredBlend::Blend(swf::BlendMode::Darken),
        Some("difference") => AuthoredBlend::Blend(swf::BlendMode::Difference),
        Some("add") => AuthoredBlend::Blend(swf::BlendMode::Add),
        Some("subtract") => AuthoredBlend::Blend(swf::BlendMode::Subtract),
        Some("invert") => AuthoredBlend::Blend(swf::BlendMode::Invert),
        Some("alpha") => AuthoredBlend::Blend(swf::BlendMode::Alpha),
        Some("erase") => AuthoredBlend::Blend(swf::BlendMode::Erase),
        Some("overlay") => AuthoredBlend::Blend(swf::BlendMode::Overlay),
        Some("hardlight") => AuthoredBlend::Blend(swf::BlendMode::HardLight),
        Some(_) => AuthoredBlend::Gated,
    }
}

/// Authored `cacheAsBitmap`: absent/false (no field), authored
/// `"true"` (PO3 cache flag), or gated (unknown spelling).
pub(crate) enum AuthoredCache {
    Absent,
    Cached,
    Gated,
}

pub(crate) fn authored_cache_as_bitmap(element: &TimelineElement) -> AuthoredCache {
    match element.raw_attrs.get("cacheAsBitmap").map(String::as_str) {
        None | Some("false") => AuthoredCache::Absent,
        Some("true") => AuthoredCache::Cached,
        Some(_) => AuthoredCache::Gated,
    }
}

/// Graphic loop playback authored on an element gates when
/// it would change what the placement shows: no placement
/// field encodes per-instance sync (loop/play-once/single
/// frame + first-frame offset), and no publish oracle on
/// this box pins a baking strategy, so non-default values
/// gate loudly. Authored attrs are `loop` (schema default
/// "loop") / legacy `loopType`, plus `firstFrame`
/// (nonNegativeInteger, default 0); explicit defaults
/// (`loop="loop"`, `firstFrame="0"`) lower as plain
/// placements. Malformed firstFrame gates.
pub(crate) fn graphic_loop_gated(element: &TimelineElement) -> bool {
    if let Some(raw) = element.raw_attrs.get("firstFrame") {
        match raw.trim().parse::<u32>() {
            Ok(0) => {}
            _ => return true,
        }
    }
    let mode = element
        .raw_attrs
        .get("loopType")
        .or_else(|| element.raw_attrs.get("loop"))
        .or_else(|| element.raw_attrs.get("loopMode"));
    !matches!(mode.map(String::as_str), None | Some("loop"))
}
