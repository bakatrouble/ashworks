//! 9-slice scaling-grid lowering for XFL symbols: the
//! authored form is the four `scaleGrid{Left,Right,Top,
//! Bottom}` pixel attributes on the symbol item (JPEXS
//! schema `DOMSymbolItemType`; FFDec exports them from a
//! `DefineScalingGrid` splitter rect divided by 20).
//! Emission is exactly one `DefineScalingGrid` bound to the
//! symbol's sprite/button character id immediately after
//! its definition (Java `DefineScalingGrid` targets
//! sprite/button characters; the in-tree linker precedent
//! emits right after the sprite). Validation: all four
//! corners required, finite and within the twips range
//! (twips = px * 20; negative corners admitted — splitter
//! rects are absolute symbol-space coordinates, bounds may
//! start negative, and FFDec exports splitter/20 verbatim,
//! XFLConverter.java:2014). Corner order is not checked:
//! SWFs in the wild carry inverted or degenerate splitter
//! rects that the player loads, so they pass through
//! unchanged.
//! Instance- and stage-level grid attrs have no evidenced
//! form and gate loudly.

use ash_xfl::{DomDocument, SymbolItem, TimelineElement};

const CORNER_KEYS: [&str; 4] = [
    "scaleGridLeft",
    "scaleGridRight",
    "scaleGridTop",
    "scaleGridBottom",
];

fn has_grid_key(attrs: &ash_xfl::RawAttrs) -> bool {
    attrs.contains_key("scaleGrid") || CORNER_KEYS.iter().any(|key| attrs.contains_key(*key))
}

/// Derive the authored symbol grid as a twips splitter
/// rect: outer `None` gates (single-attr form, partial or
/// malformed corners, out-of-range values), inner `None`
/// means unauthored (no tag emitted).
#[expect(
    clippy::option_option,
    reason = "outer None gates; inner None = unauthored"
)]
#[expect(
    clippy::cast_possible_truncation,
    reason = "twips range-checked against i32 below before rounding casts"
)]
pub(crate) fn authored_scale_grid(
    symbol: &SymbolItem,
) -> Option<Option<swf::Rectangle<swf::Twips>>> {
    if symbol.raw_attrs.contains_key("scaleGrid") {
        return None;
    }
    if !CORNER_KEYS
        .iter()
        .any(|key| symbol.raw_attrs.contains_key(*key))
    {
        return Some(None);
    }
    let (left, right, top, bottom) = symbol.scale_grid_corners?;
    let max_px = f64::from(i32::MAX) / 20.0;
    if !left.is_finite()
        || !right.is_finite()
        || !top.is_finite()
        || !bottom.is_finite()
        || left < -max_px
        || top < -max_px
        || right < -max_px
        || bottom < -max_px
        || right > max_px
        || bottom > max_px
    {
        return None;
    }
    let tw = |v: f64| swf::Twips::new((v * 20.0).round() as i32);
    Some(Some(swf::Rectangle {
        x_min: tw(left),
        x_max: tw(right),
        y_min: tw(top),
        y_max: tw(bottom),
    }))
}

/// Instance-level grid attrs are unevidenced (the schema
/// carries them on symbol items only) and gate.
pub(crate) fn instance_scale_grid_gated(element: &TimelineElement) -> bool {
    has_grid_key(&element.raw_attrs)
}

/// Stage/document-level grids have no character to bind
/// to and gate the document.
pub(crate) fn document_scale_grid_gated(document: &DomDocument) -> bool {
    has_grid_key(&document.raw_attrs) || has_grid_key(&document.stage.raw_attrs)
}

impl crate::xfl_sprite::Lowerer<'_> {
    /// Emit the symbol's `DefineScalingGrid` right after
    /// its definition tag (already pushed by the caller).
    pub(crate) fn emit_symbol_scale_grid(
        &mut self,
        grid: Option<swf::Rectangle<swf::Twips>>,
        id: u16,
    ) {
        if let Some(splitter_rect) = grid {
            self.defs
                .push(swf::Tag::DefineScalingGrid { id, splitter_rect });
        }
    }
}
