//! Motion-object filter-curve support: one filter family per span
//! with landed channels only.

use ash_xfl::{Frame, MotionObject, MotionProperty};

/// Landed filter curve channels.
const ALLOWED: [&str; 35] = [
    "Blur_BlurX",
    "Blur_BlurY",
    "Glow_BlurX",
    "Glow_BlurY",
    "Glow_Strength",
    "Glow_Color",
    "AdjColor_Brightness",
    "AdjColor_Contrast",
    "AdjColor_Saturation",
    "AdjColor_Hue",
    "DropShadow_BlurX",
    "DropShadow_BlurY",
    "DropShadow_Strength",
    "DropShadow_Angle",
    "DropShadow_Distance",
    "DropShadow_Color",
    "Bevel_BlurX",
    "Bevel_BlurY",
    "Bevel_Strength",
    "Bevel_Angle",
    "Bevel_Distance",
    "Bevel_HilightColor",
    "Bevel_ShadowColor",
    "GradientGlow_BlurX",
    "GradientGlow_BlurY",
    "GradientGlow_Strength",
    "GradientGlow_Angle",
    "GradientGlow_Distance",
    "GradientGlow_Gradient",
    "GradientBevel_BlurX",
    "GradientBevel_BlurY",
    "GradientBevel_Strength",
    "GradientBevel_Angle",
    "GradientBevel_Distance",
    "GradientBevel_Gradient",
];

/// Filter-family property ids (the prefixes the
/// motion validation loop admits).
pub(crate) fn filter_family_prop(id: &str) -> bool {
    id.starts_with("Blur_")
        || id.starts_with("Glow_")
        || id.starts_with("DropShadow_")
        || id.starts_with("AdjColor_")
        || id.starts_with("Bevel_")
        || id.starts_with("GradientGlow_")
        || id.starts_with("GradientBevel_")
}

/// Channels the filter-curve evaluator actually applies
/// (`ALLOWED` above); every other filter-family channel
/// (quality, knockout, inner shadow, ...) is carried by
/// the start element's authored filter.
pub(crate) fn evaluated_filter_prop(id: &str) -> bool {
    ALLOWED.contains(&id)
}

/// True when a property cannot vary over the span: no
/// keyframes (a constant `value` attr, as FFDec writes
/// quality/knockout channels) or every keyframe holds
/// the first keyframe's anchor/handles/colors.
fn prop_constant(prop: &MotionProperty) -> bool {
    let Some(first) = prop.keyframes.first() else {
        return true;
    };
    prop.keyframes.iter().all(|k| {
        k.anchor.to_bits() == first.anchor.to_bits()
            && k.previous.1.to_bits() == first.anchor.to_bits()
            && k.next.1.to_bits() == first.anchor.to_bits()
            && k.color_value == first.color_value
            && k.gradient_colors == first.gradient_colors
            && k.gradient_indexes == first.gradient_indexes
    })
}

pub(crate) fn filter_curves_supported(mo: &MotionObject, frame: &Frame, end: &Frame) -> bool {
    let props: Vec<&str> = mo
        .properties
        .iter()
        .filter(|p| p.enabled)
        .map(|p| p.id.as_str())
        .collect();
    let blur = props.iter().filter(|id| id.starts_with("Blur_")).count();
    let glow = props.iter().filter(|id| id.starts_with("Glow_")).count();
    let shadow = props
        .iter()
        .filter(|id| id.starts_with("DropShadow_"))
        .count();
    let adjust = props
        .iter()
        .filter(|id| id.starts_with("AdjColor_"))
        .count();
    let bevel = props.iter().filter(|id| id.starts_with("Bevel_")).count();
    let gradient_glow = props
        .iter()
        .filter(|id| id.starts_with("GradientGlow_"))
        .count();
    let gradient_bevel = props
        .iter()
        .filter(|id| id.starts_with("GradientBevel_"))
        .count();
    if blur + glow + shadow + adjust + bevel + gradient_glow + gradient_bevel == 0 {
        return true;
    }
    // One family per span; ids limited to landed channels.
    let families = [
        blur > 0,
        glow > 0,
        shadow > 0,
        adjust > 0,
        bevel > 0,
        gradient_glow > 0,
        gradient_bevel > 0,
    ]
    .iter()
    .filter(|b| **b)
    .count();
    if families != 1 {
        return false;
    }
    // Unevaluated filter channels (quality, knockout,
    // ...) are supported only when constant over the
    // span: the evaluator never applies them, so the
    // start element's authored filter value stands.
    if !mo
        .properties
        .iter()
        .filter(|p| p.enabled && filter_family_prop(&p.id))
        .all(|p| evaluated_filter_prop(&p.id) || prop_constant(p))
    {
        return false;
    }
    let kind_ok = |f: &ash_xfl::FilterEntry, glow: bool, shadow: bool| {
        if gradient_glow > 0 {
            matches!(f.kind, ash_xfl::FilterKind::GradientGlow(_))
        } else if gradient_bevel > 0 {
            matches!(f.kind, ash_xfl::FilterKind::GradientBevel(_))
        } else if bevel > 0 {
            matches!(f.kind, ash_xfl::FilterKind::Bevel(_))
        } else if adjust > 0 {
            matches!(f.kind, ash_xfl::FilterKind::AdjustColor(_))
        } else if glow {
            matches!(f.kind, ash_xfl::FilterKind::Glow(_))
        } else if shadow {
            matches!(f.kind, ash_xfl::FilterKind::DropShadow(_))
        } else {
            matches!(f.kind, ash_xfl::FilterKind::Blur(_))
        }
    };
    frame.elements.len() == end.elements.len()
        && frame.elements.iter().zip(&end.elements).all(|(a, b)| {
            a.filters.len() == b.filters.len()
                && a.filters.iter().zip(&b.filters).all(|(x, y)| {
                    kind_ok(x, glow > 0, shadow > 0) == kind_ok(y, glow > 0, shadow > 0)
                })
                && a.filters
                    .iter()
                    .filter(|x| kind_ok(x, glow > 0, shadow > 0))
                    .count()
                    <= 1
        })
}
