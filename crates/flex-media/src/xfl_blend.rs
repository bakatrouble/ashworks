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
        // FFDec's XFL writer emits the upstream
        // misspelling "hardligh" for blend index 14
        // (XFLConverter BLEND_MODES table); accept it
        // alongside the schema spelling so FFDec-
        // produced projects lower.
        Some("hardlight" | "hardligh") => AuthoredBlend::Blend(swf::BlendMode::HardLight),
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

/// Graphic loop playback authored on an instance
/// (`loop` schema default "loop" / legacy `loopType` /
/// `loopMode`, plus `firstFrame` 0-based frame index,
/// default 0). Only the schema-pinned modes bake
/// (`xfl_graphic`); reverse modes and `lastFrame` range
/// attrs (newer authoring than the pinned schema) and
/// malformed/unknown values gate. `loop`+`firstFrame=0`
/// is `Plain` (sprite playback from placement coincides
/// with loop sync; byte-identical to the landed path).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum AuthoredGraphicLoop {
    Plain,
    Loop { first: u32 },
    PlayOnce { first: u32 },
    SingleFrame { first: u32 },
    Gated,
}

impl AuthoredGraphicLoop {
    #[must_use]
    pub(crate) fn is_bake(self) -> bool {
        !matches!(self, Self::Plain | Self::Gated)
    }
}

pub(crate) fn authored_graphic_loop(element: &TimelineElement) -> AuthoredGraphicLoop {
    use AuthoredGraphicLoop as G;
    if element
        .raw_attrs
        .get("lastFrame")
        .is_some_and(|v| !v.is_empty())
    {
        return G::Gated;
    }
    let first = match element.raw_attrs.get("firstFrame") {
        None => 0,
        Some(raw) => match raw.trim().parse::<u32>() {
            Ok(v) => v,
            Err(_) => return G::Gated,
        },
    };
    let mode = element
        .raw_attrs
        .get("loopType")
        .or_else(|| element.raw_attrs.get("loop"))
        .or_else(|| element.raw_attrs.get("loopMode"));
    match mode.map(String::as_str) {
        None | Some("loop") => {
            if first == 0 {
                G::Plain
            } else {
                G::Loop { first }
            }
        }
        Some("play once") => G::PlayOnce { first },
        Some("single frame") => G::SingleFrame { first },
        Some(_) => G::Gated,
    }
}

/// Button-route gate: any non-plain graphic loop spec
/// gates (buttons have no baking path).
pub(crate) fn graphic_loop_gated(element: &TimelineElement) -> bool {
    !matches!(authored_graphic_loop(element), AuthoredGraphicLoop::Plain)
}
