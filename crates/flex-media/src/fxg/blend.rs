//! FXG blend-mode mapping (Java `BlendMode` ordinals).
//!
//! `FXG2SWFTranscoder.createBlendMode` returns `value.ordinal()`
//! (`FXG2SWFTranscoder.java:1213-1216`); the enum declaration order is
//! `NORMAL0, NORMAL, LAYER, MULTIPLY, SCREEN, LIGHTEN, DARKEN,
//! DIFFERENCE, ADD, SUBTRACT, INVERT, ALPHA, ERASE, OVERLAY,
//! HARDLIGHT, AUTO, COLORDODGE, ...` (`BlendMode.java:70-131`). SWF
//! `BlendMode` byte values follow the same ordinals for the non-PixelBender
//! modes. `AUTO` on a leaf becomes `NORMAL` (`:358-359`); on a group the
//! Java `group()` override maps AUTO to NORMAL when alpha is 0/1 (or for
//! mobile), else LAYER (`:428-438`). PixelBender modes (COLORDODGE and
//! above) do not fit in the PO3 blend byte and shell to AS3
//! (`FlexFXG2SWFTranscoder.java:350-366`); they get `None` here.

use super::tree::FxgNode;

/// Map one FXG `blendMode` attribute to its Java `BlendMode.ordinal()`
/// (SWF byte). `AUTO` resolves with the leaf rule (→ NORMAL) when
/// `group` is false, with the group rule (NORMAL at alpha 0/1, else
/// LAYER) when true. Unknown/PixelBender modes return `None` (the
/// advanced-graphics path owns them).
pub(super) fn blend_mode(node: &FxgNode, group: bool) -> Option<swf::BlendMode> {
    let raw_name = node.attr("blendMode").unwrap_or("auto");
    // Java enum parsing is case-insensitive (`BlendMode.fromString`
    // lowercases the FXG attribute before lookup).
    let lowered = raw_name.to_lowercase();
    let raw = lowered.as_str();
    let name = match raw {
        "auto" if group => {
            let alpha = node.attr("alpha").and_then(|v| v.parse::<f32>().ok());
            if matches!(alpha, Some(0.0) | Some(1.0)) || node.attr("mobile") == Some("true") {
                "normal"
            } else {
                "layer"
            }
        }
        "auto" => "normal",
        other => other,
    };
    // Java ordinal values (BlendMode.java:70-131).
    let ordinal = match name {
        "normal0" => 0u8,
        "normal" => 1,
        "layer" => 2,
        "multiply" => 3,
        "screen" => 4,
        "lighten" => 5,
        "darken" => 6,
        "difference" => 7,
        "add" => 8,
        "subtract" => 9,
        "invert" => 10,
        "alpha" => 11,
        "erase" => 12,
        "overlay" => 13,
        "hardlight" => 14,
        _ => return None, // AUTO and PixelBender modes
    };
    swf::BlendMode::from_u8(ordinal)
}

/// True for the PixelBender/advanced blend modes Java routes to AS3
/// (`FlexFXG2SWFTranscoder.java:350-366`, `BlendMode.java:117-131`).
pub(super) fn needs_pixel_bender(node: &FxgNode) -> bool {
    is_pixel_bender(node.attr("blendMode"))
}

/// Attribute-string twin for callers over the text tree (Java
/// `hasAdvancedGraphics`, FlexFXG2SWFTranscoder.java:350-366).
pub(super) fn is_pixel_bender(attr: Option<&str>) -> bool {
    matches!(
        attr.map(str::to_lowercase).as_deref(),
        Some(
            "colordodge"
                | "colorburn"
                | "exclusion"
                | "softlight"
                | "hue"
                | "saturation"
                | "color"
                | "luminosity"
        )
    )
}
