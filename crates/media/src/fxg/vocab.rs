//! FXG 1.0/2.0 element vocabulary plus attribute allow-lists.
//!
//! Java map: `FXG_v2_0_Handler` / `FXG_v1_0_Handler`
//! (`DEFAULT_FXG_*_NODES` registrations) for the element sets, plus each
//! DOM node's `setAttribute` chain (`GraphicNode`, `RectNode`,
//! `EllipseNode`, `LineNode`, `PathNode`, `GroupNode`, `DefinitionNode`,
//! `LibraryNode`, `BitmapGraphicNode`, the fill/stroke/gradient/filter
//! nodes, `ColorTransformNode`, `PlaceObjectNode`, and the `TextHelper`
//! attribute union for the rich-text nodes). Child placement
//! (`addChild` rules) is not modeled: every start tag is checked against
//! the vocabulary whatever its parent is, exactly like the scanner's
//! unknown-element gate; definition references (`<D1/>`) resolve through
//! the caller-owned definition table (see [`validate`](super::validate)).

use super::attrs::{
    BEVEL_ATTRS, DROP_SHADOW_ATTRS, GLOW_ATTRS, GRADIENT_BEVEL_ATTRS, GRADIENT_GLOW_ATTRS,
    PLACE_ATTRS, TEXT_ATTRS,
};

pub(crate) enum ElementRule {
    /// The `Graphic` root (version + canvas attributes).
    Graphic,
    /// Attributes restricted to the allow-list (anything else is
    /// `InvalidNodeAttribute`).
    Attrs(&'static [&'static str]),
    /// Property/structural node (`fill`, `stroke`, `content`, …):
    /// any attribute is `InvalidNodeAttribute`.
    Bare,
}

/// Vocabulary rule for one element in one FXG major version.
pub(crate) fn rule_for(name: &str, major: u32) -> Option<ElementRule> {
    if major == 1 {
        return rule_for_v1(name);
    }
    Some(match name {
        "Graphic" => ElementRule::Graphic,
        "Rect" => ElementRule::Attrs(RECT_ATTRS),
        "Ellipse" => ElementRule::Attrs(ELLIPSE_ATTRS),
        "Line" => ElementRule::Attrs(LINE_ATTRS),
        "Path" => ElementRule::Attrs(PATH_ATTRS),
        "Group" => ElementRule::Attrs(GROUP_ATTRS),
        "Library" => ElementRule::Attrs(&[]),
        "Definition" => ElementRule::Attrs(&["name"]),
        "BitmapImage" | "BitmapGraphic" => ElementRule::Attrs(BITMAP_ATTRS),
        "SolidColor" => ElementRule::Attrs(&["alpha", "color", "id"]),
        "LinearGradient" => ElementRule::Attrs(LINEAR_GRADIENT_ATTRS),
        "RadialGradient" => ElementRule::Attrs(RADIAL_GRADIENT_ATTRS),
        "BitmapFill" => ElementRule::Attrs(BITMAP_FILL_ATTRS),
        "GradientEntry" => ElementRule::Attrs(&["alpha", "color", "ratio"]),
        "SolidColorStroke" => ElementRule::Attrs(SOLID_STROKE_ATTRS),
        "LinearGradientStroke" => ElementRule::Attrs(LINEAR_STROKE_ATTRS),
        "RadialGradientStroke" => ElementRule::Attrs(RADIAL_STROKE_ATTRS),
        "ColorTransform" => ElementRule::Attrs(COLOR_TRANSFORM_ATTRS),
        "Matrix" => ElementRule::Attrs(&["a", "b", "c", "d", "tx", "ty"]),
        "Transform" | "PlaceObject" => ElementRule::Attrs(PLACE_ATTRS),
        "fill" | "stroke" | "filters" | "transform" | "matrix" | "colorTransform" | "Private" => {
            ElementRule::Bare
        }
        "mask" | "content" => ElementRule::Bare,
        "RichText" | "TextGraphic" | "p" | "div" | "span" | "a" | "img" | "tcy" | "br" | "tab"
        | "format" | "TextLayoutFormat" | "linkNormalFormat" | "linkHoverFormat"
        | "linkActiveFormat" => ElementRule::Attrs(TEXT_ATTRS),
        "DropShadowFilter" => ElementRule::Attrs(DROP_SHADOW_ATTRS),
        "BevelFilter" => ElementRule::Attrs(BEVEL_ATTRS),
        "GlowFilter" => ElementRule::Attrs(GLOW_ATTRS),
        "GradientBevelFilter" => ElementRule::Attrs(GRADIENT_BEVEL_ATTRS),
        "GradientGlowFilter" => ElementRule::Attrs(GRADIENT_GLOW_ATTRS),
        "BlurFilter" => ElementRule::Attrs(&["blurX", "blurY", "quality"]),
        "ColorMatrixFilter" => ElementRule::Attrs(&["matrix"]),
        _ => return None,
    })
}

/// FXG 1.0 vocabulary (`FXG_v1_0_Handler`: no `RichText`, no `div`/`a`/`tcy`
/// /`tab`/`img`/`BitmapImage`, no link formats; `TextGraphic` instead).
fn rule_for_v1(name: &str) -> Option<ElementRule> {
    Some(match name {
        "Graphic" => ElementRule::Graphic,
        "Rect" => ElementRule::Attrs(RECT_ATTRS),
        "Ellipse" => ElementRule::Attrs(ELLIPSE_ATTRS),
        "Line" => ElementRule::Attrs(LINE_ATTRS),
        "Path" => ElementRule::Attrs(PATH_ATTRS),
        "Group" => ElementRule::Attrs(GROUP_ATTRS),
        "Library" => ElementRule::Attrs(&[]),
        "Definition" => ElementRule::Attrs(&["name"]),
        "BitmapGraphic" => ElementRule::Attrs(BITMAP_ATTRS),
        "SolidColor" => ElementRule::Attrs(&["alpha", "color", "id"]),
        "LinearGradient" => ElementRule::Attrs(LINEAR_GRADIENT_ATTRS),
        "RadialGradient" => ElementRule::Attrs(RADIAL_GRADIENT_ATTRS),
        "BitmapFill" => ElementRule::Attrs(BITMAP_FILL_ATTRS),
        "GradientEntry" => ElementRule::Attrs(&["alpha", "color", "ratio"]),
        "SolidColorStroke" => ElementRule::Attrs(SOLID_STROKE_ATTRS),
        "LinearGradientStroke" => ElementRule::Attrs(LINEAR_STROKE_ATTRS),
        "RadialGradientStroke" => ElementRule::Attrs(RADIAL_STROKE_ATTRS),
        "ColorTransform" => ElementRule::Attrs(COLOR_TRANSFORM_ATTRS),
        "Matrix" => ElementRule::Attrs(&["a", "b", "c", "d", "tx", "ty"]),
        "Transform" | "PlaceObject" => ElementRule::Attrs(PLACE_ATTRS),
        "fill" | "stroke" | "filters" | "transform" | "matrix" | "colorTransform" | "Private" => {
            ElementRule::Bare
        }
        "mask" | "content" => ElementRule::Bare,
        "TextGraphic" | "p" | "span" | "br" | "format" => ElementRule::Attrs(TEXT_ATTRS),
        "DropShadowFilter" => ElementRule::Attrs(DROP_SHADOW_ATTRS),
        "BevelFilter" => ElementRule::Attrs(BEVEL_ATTRS),
        "GlowFilter" => ElementRule::Attrs(GLOW_ATTRS),
        "GradientBevelFilter" => ElementRule::Attrs(GRADIENT_BEVEL_ATTRS),
        "GradientGlowFilter" => ElementRule::Attrs(GRADIENT_GLOW_ATTRS),
        "BlurFilter" => ElementRule::Attrs(&["blurX", "blurY", "quality"]),
        "ColorMatrixFilter" => ElementRule::Attrs(&["matrix"]),
        _ => return None,
    })
}

const RECT_ATTRS: &[&str] = &[
    "alpha",
    "blendMode",
    "bottomLeftRadiusX",
    "bottomLeftRadiusY",
    "bottomRightRadiusX",
    "bottomRightRadiusY",
    "height",
    "id",
    "luminosityClip",
    "luminosityInvert",
    "maskType",
    "radiusX",
    "radiusY",
    "rotation",
    "scaleX",
    "scaleY",
    "topLeftRadiusX",
    "topLeftRadiusY",
    "topRightRadiusX",
    "topRightRadiusY",
    "visible",
    "width",
    "x",
    "y",
];

const ELLIPSE_ATTRS: &[&str] = &[
    "alpha",
    "blendMode",
    "height",
    "id",
    "luminosityClip",
    "luminosityInvert",
    "maskType",
    "rotation",
    "scaleX",
    "scaleY",
    "visible",
    "width",
    "x",
    "y",
];

const LINE_ATTRS: &[&str] = &[
    "alpha",
    "blendMode",
    "id",
    "luminosityClip",
    "luminosityInvert",
    "maskType",
    "rotation",
    "scaleX",
    "scaleY",
    "visible",
    "x",
    "xFrom",
    "xTo",
    "y",
    "yFrom",
    "yTo",
];

const PATH_ATTRS: &[&str] = &[
    "alpha",
    "blendMode",
    "data",
    "id",
    "luminosityClip",
    "luminosityInvert",
    "maskType",
    "rotation",
    "scaleX",
    "scaleY",
    "visible",
    "winding",
    "x",
    "y",
];

const GROUP_ATTRS: &[&str] = &[
    "alpha",
    "blendMode",
    "id",
    "luminosityClip",
    "luminosityInvert",
    "maskType",
    "rotation",
    "scaleGridBottom",
    "scaleGridLeft",
    "scaleGridRight",
    "scaleGridTop",
    "scaleX",
    "scaleY",
    "visible",
    "x",
    "y",
];

const BITMAP_ATTRS: &[&str] = &[
    "alpha",
    "blendMode",
    "fillMode",
    "height",
    "id",
    "luminosityClip",
    "luminosityInvert",
    "maskType",
    "repeat",
    "rotation",
    "scaleX",
    "scaleY",
    "source",
    "visible",
    "width",
    "x",
    "y",
];

const LINEAR_GRADIENT_ATTRS: &[&str] = &[
    "id",
    "interpolationMethod",
    "rotation",
    "scaleX",
    "spreadMethod",
    "x",
    "y",
];

const RADIAL_GRADIENT_ATTRS: &[&str] = &[
    "focalPointRatio",
    "id",
    "interpolationMethod",
    "rotation",
    "scaleX",
    "scaleY",
    "spreadMethod",
    "x",
    "y",
];

const BITMAP_FILL_ATTRS: &[&str] = &[
    "fillMode", "id", "repeat", "rotation", "scaleX", "scaleY", "source", "x", "y",
];

const SOLID_STROKE_ATTRS: &[&str] = &[
    "alpha",
    "caps",
    "color",
    "id",
    "joints",
    "miterLimit",
    "pixelHinting",
    "scaleMode",
    "weight",
];

const LINEAR_STROKE_ATTRS: &[&str] = &[
    "caps",
    "id",
    "interpolationMethod",
    "joints",
    "miterLimit",
    "pixelHinting",
    "rotation",
    "scaleMode",
    "scaleX",
    "spreadMethod",
    "weight",
    "x",
    "y",
];

const RADIAL_STROKE_ATTRS: &[&str] = &[
    "caps",
    "focalPointRatio",
    "id",
    "interpolationMethod",
    "joints",
    "miterLimit",
    "pixelHinting",
    "rotation",
    "scaleMode",
    "scaleX",
    "scaleY",
    "spreadMethod",
    "weight",
    "x",
    "y",
];

const COLOR_TRANSFORM_ATTRS: &[&str] = &[
    "alphaMultiplier",
    "alphaOffset",
    "blueMultiplier",
    "blueOffset",
    "greenMultiplier",
    "greenOffset",
    "redMultiplier",
    "redOffset",
];
