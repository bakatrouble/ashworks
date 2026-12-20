//! Filter entry model (`<filters>` children on timeline
//! elements); lowering lives in `flex-media`.

use crate::model::RawAttrs;
use crate::timeline::{attr, child, local, parse_f64, raw_attrs};
use roxmltree::Node;

/// Typed `DropShadowFilter` fields as authored; absent attributes
/// stay `None` (lowering supplies the paired-export defaults).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DropShadowData {
    pub blur_x: Option<f64>,
    pub blur_y: Option<f64>,
    /// `angle` attribute (degrees) when present.
    pub angle: Option<f64>,
    pub distance: Option<f64>,
    pub strength: Option<f64>,
    /// `quality` attribute (pass count) when present.
    pub quality: Option<f64>,
    pub knockout: bool,
    pub inner: bool,
    pub hide_object: bool,
    pub color: Option<String>,
    pub alpha: Option<f64>,
}

/// Typed `GlowFilter` fields as authored; absent attributes
/// stay `None` (lowering supplies the Animate paired-export
/// defaults: blur 5, strength 1, quality 1, red opaque).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlowData {
    pub blur_x: Option<f64>,
    pub blur_y: Option<f64>,
    pub strength: Option<f64>,
    /// `quality` attribute (pass count) when present.
    pub quality: Option<f64>,
    pub inner: bool,
    pub knockout: bool,
    pub color: Option<String>,
    pub alpha: Option<f64>,
}

/// Typed `BlurFilter` fields as authored; absent attributes
/// stay `None` (lowering supplies the paired defaults).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BlurData {
    pub blur_x: Option<f64>,
    pub blur_y: Option<f64>,
    /// `quality` attribute (pass count) when present.
    pub quality: Option<f64>,
}

/// Typed `BevelFilter` fields as authored; absent attributes
/// stay `None` (lowering supplies the paired defaults:
/// blur 5, angle 45, distance 5, strength 1, quality 1,
/// highlight white, shadow black, type absent = inner).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BevelData {
    pub blur_x: Option<f64>,
    pub blur_y: Option<f64>,
    /// `angle` attribute (degrees) when present.
    pub angle: Option<f64>,
    pub distance: Option<f64>,
    pub strength: Option<f64>,
    /// `quality` attribute (pass count) when present.
    pub quality: Option<f64>,
    pub knockout: bool,
    /// `type` attribute (`inner`/`outer`/`full`) as authored.
    pub bevel_type: Option<String>,
    pub highlight_color: Option<String>,
    pub highlight_alpha: Option<f64>,
    pub shadow_color: Option<String>,
    pub shadow_alpha: Option<f64>,
}

/// One `<GradientEntry>` stop of a gradient filter as
/// authored; absent attributes stay `None`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GradientEntryData {
    pub color: Option<String>,
    pub alpha: Option<f64>,
    pub ratio: Option<f64>,
}

/// Typed `GradientBevelFilter`/`GradientGlowFilter` fields
/// as authored (FFDec writes both with the same attr table;
/// SWF lowers both to one record shape). Absent attributes
/// stay `None` (lowering supplies the bevel paired
/// defaults: blur 5, angle 45, distance 5, strength 1,
/// quality 1, type absent = inner).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GradientFilterData {
    pub blur_x: Option<f64>,
    pub blur_y: Option<f64>,
    /// `angle` attribute (degrees) when present.
    pub angle: Option<f64>,
    pub distance: Option<f64>,
    pub strength: Option<f64>,
    /// `quality` attribute (pass count) when present.
    pub quality: Option<f64>,
    pub knockout: bool,
    /// `type` attribute (`inner`/`outer`/`full`) as authored.
    pub bevel_type: Option<String>,
    pub entries: Vec<GradientEntryData>,
}

/// Typed `AdjustColorFilter` fields as authored (integer
/// percent/degree values in Animate files); absent
/// attributes stay `None` (lowering defaults neutral 0).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AdjustColorData {
    pub brightness: Option<f64>,
    pub contrast: Option<f64>,
    pub saturation: Option<f64>,
    pub hue: Option<f64>,
}

/// One `<filters>` entry: typed drop shadow/glow/blur/bevel/
/// gradient bevel/glow/adjust color, or the authored kind
/// name preserved raw for kinds lowering does not support.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterKind {
    DropShadow(DropShadowData),
    Glow(GlowData),
    Blur(BlurData),
    Bevel(BevelData),
    GradientBevel(GradientFilterData),
    GradientGlow(GradientFilterData),
    AdjustColor(AdjustColorData),
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterEntry {
    pub kind: FilterKind,
    pub raw_attrs: RawAttrs,
}

pub(crate) fn parse_filters(node: Node) -> Vec<FilterEntry> {
    let Some(filters) = child(node, "filters") else {
        return Vec::new();
    };
    filters
        .children()
        .filter(Node::is_element)
        .map(|filter| {
            let flag = |name: &str| attr(filter, name) == Some("true");
            let kind = match local(filter) {
                "DropShadowFilter" => FilterKind::DropShadow(DropShadowData {
                    blur_x: parse_f64(attr(filter, "blurX")),
                    blur_y: parse_f64(attr(filter, "blurY")),
                    angle: parse_f64(attr(filter, "angle")),
                    distance: parse_f64(attr(filter, "distance")),
                    strength: parse_f64(attr(filter, "strength")),
                    quality: parse_f64(attr(filter, "quality")),
                    knockout: flag("knockout"),
                    inner: flag("inner"),
                    hide_object: flag("hideObject"),
                    color: attr(filter, "color").map(str::to_string),
                    alpha: parse_f64(attr(filter, "alpha")),
                }),
                "GlowFilter" => FilterKind::Glow(GlowData {
                    blur_x: parse_f64(attr(filter, "blurX")),
                    blur_y: parse_f64(attr(filter, "blurY")),
                    strength: parse_f64(attr(filter, "strength")),
                    quality: parse_f64(attr(filter, "quality")),
                    inner: flag("inner"),
                    knockout: flag("knockout"),
                    color: attr(filter, "color").map(str::to_string),
                    alpha: parse_f64(attr(filter, "alpha")),
                }),
                "BlurFilter" => FilterKind::Blur(BlurData {
                    blur_x: parse_f64(attr(filter, "blurX")),
                    blur_y: parse_f64(attr(filter, "blurY")),
                    quality: parse_f64(attr(filter, "quality")),
                }),
                "BevelFilter" => FilterKind::Bevel(BevelData {
                    blur_x: parse_f64(attr(filter, "blurX")),
                    blur_y: parse_f64(attr(filter, "blurY")),
                    angle: parse_f64(attr(filter, "angle")),
                    distance: parse_f64(attr(filter, "distance")),
                    strength: parse_f64(attr(filter, "strength")),
                    quality: parse_f64(attr(filter, "quality")),
                    knockout: flag("knockout"),
                    bevel_type: attr(filter, "type").map(str::to_string),
                    highlight_color: attr(filter, "highlightColor").map(str::to_string),
                    highlight_alpha: parse_f64(attr(filter, "highlightAlpha")),
                    shadow_color: attr(filter, "shadowColor").map(str::to_string),
                    shadow_alpha: parse_f64(attr(filter, "shadowAlpha")),
                }),
                "GradientBevelFilter" | "GradientGlowFilter" => {
                    let entries = crate::timeline::children_named(filter, "GradientEntry")
                        .iter()
                        .map(|stop| GradientEntryData {
                            color: attr(*stop, "color").map(str::to_string),
                            alpha: parse_f64(attr(*stop, "alpha")),
                            ratio: parse_f64(attr(*stop, "ratio")),
                        })
                        .collect();
                    let data = GradientFilterData {
                        blur_x: parse_f64(attr(filter, "blurX")),
                        blur_y: parse_f64(attr(filter, "blurY")),
                        angle: parse_f64(attr(filter, "angle")),
                        distance: parse_f64(attr(filter, "distance")),
                        strength: parse_f64(attr(filter, "strength")),
                        quality: parse_f64(attr(filter, "quality")),
                        knockout: flag("knockout"),
                        bevel_type: attr(filter, "type").map(str::to_string),
                        entries,
                    };
                    if local(filter) == "GradientBevelFilter" {
                        FilterKind::GradientBevel(data)
                    } else {
                        FilterKind::GradientGlow(data)
                    }
                }
                "AdjustColorFilter" => FilterKind::AdjustColor(AdjustColorData {
                    brightness: parse_f64(attr(filter, "brightness")),
                    contrast: parse_f64(attr(filter, "contrast")),
                    saturation: parse_f64(attr(filter, "saturation")),
                    hue: parse_f64(attr(filter, "hue")),
                }),
                other => FilterKind::Unknown(other.to_string()),
            };
            FilterEntry {
                kind,
                raw_attrs: raw_attrs(filter),
            }
        })
        .collect()
}
