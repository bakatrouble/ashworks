//! FXG attribute tables: canvas, filters, and the text-format union.
//!
//! Split from [`vocab`](super::vocab) for the layout cap. Values mirror the
//! Java DOM `setAttribute` chains (per-filter nodes, the `GraphicNode`
//! canvas set, and the `TextHelper` union for the rich-text nodes).

/// `GraphicNode` attributes (version + canvas + scale-9 + mask type).
pub(crate) const GRAPHIC_ATTRS: &[&str] = &[
    "luminosityClip",
    "luminosityInvert",
    "maskType",
    "scaleGridBottom",
    "scaleGridLeft",
    "scaleGridRight",
    "scaleGridTop",
    "version",
    "viewHeight",
    "viewWidth",
];

/// Shared `GraphicContentNode` placement attributes.
pub(crate) const PLACE_ATTRS: &[&str] = &[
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
    "y",
];

pub(crate) const DROP_SHADOW_ATTRS: &[&str] = &[
    "alpha",
    "angle",
    "blurX",
    "blurY",
    "color",
    "distance",
    "hideObject",
    "inner",
    "knockout",
    "quality",
    "strength",
];

pub(crate) const BEVEL_ATTRS: &[&str] = &[
    "angle",
    "blurX",
    "blurY",
    "distance",
    "highlightAlpha",
    "highlightColor",
    "knockout",
    "quality",
    "shadowAlpha",
    "shadowColor",
    "strength",
    "type",
];

pub(crate) const GLOW_ATTRS: &[&str] = &[
    "alpha", "blurX", "blurY", "color", "inner", "knockout", "quality", "strength",
];

pub(crate) const GRADIENT_BEVEL_ATTRS: &[&str] = &[
    "angle", "blurX", "blurY", "distance", "knockout", "quality", "strength", "type",
];

pub(crate) const GRADIENT_GLOW_ATTRS: &[&str] = &[
    "angle", "blurX", "blurY", "distance", "inner", "knockout", "quality", "strength",
];

/// `TextHelper` + `GraphicContentNode` attribute union for the rich-text
/// nodes (`RichText`, `TextGraphic`, `p`, `div`, `span`, `a`, …): per-node
/// precision is a documented gap, the union keeps every corpus file
/// passing while unknown elements/attributes on graphic nodes still fail.
pub(crate) const TEXT_ATTRS: &[&str] = &[
    "alignmentBaseline",
    "alpha",
    "backgroundAlpha",
    "backgroundColor",
    "baselineShift",
    "blendMode",
    "blockProgression",
    "breakOpportunity",
    "color",
    "columnCount",
    "columnGap",
    "columnWidth",
    "digitCase",
    "digitWidth",
    "direction",
    "dominantBaseline",
    "firstBaselineOffset",
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "height",
    "href",
    "id",
    "justificationRule",
    "justificationStyle",
    "kerning",
    "leadingModel",
    "ligatureLevel",
    "lineBreak",
    "lineHeight",
    "lineThrough",
    "locale",
    "luminosityClip",
    "luminosityInvert",
    "marginBottom",
    "marginLeft",
    "marginRight",
    "marginTop",
    "maskType",
    "paddingBottom",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "paragraphEndIndent",
    "paragraphSpaceAfter",
    "paragraphSpaceBefore",
    "paragraphStartIndent",
    "rotation",
    "scaleX",
    "scaleY",
    "source",
    "tabStops",
    "target",
    "textAlign",
    "textAlignLast",
    "textAlpha",
    "textDecoration",
    "textIndent",
    "textJustify",
    "textRotation",
    "tracking",
    "trackingLeft",
    "trackingRight",
    "typographicCase",
    "verticalAlign",
    "visible",
    "whiteSpaceCollapse",
    "width",
    "x",
    "y",
];
