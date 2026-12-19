//! Motion-object filter-curve support gate
//! (follow-ups 83-87): one filter family per span
//! with landed channels only.

use flex_xfl::{Frame, MotionObject};

/// Landed filter curve channels (follow-ups 83-87).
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
    let allowed = |id: &str| ALLOWED.contains(&id);
    if !props
        .iter()
        .filter(|id| {
            id.starts_with("Blur_")
                || id.starts_with("Glow_")
                || id.starts_with("DropShadow_")
                || id.starts_with("AdjColor_")
                || id.starts_with("Bevel_")
                || id.starts_with("GradientGlow_")
                || id.starts_with("GradientBevel_")
        })
        .all(|id| allowed(id))
    {
        return false;
    }
    let kind_ok = |f: &flex_xfl::FilterEntry, glow: bool, shadow: bool| {
        if gradient_glow > 0 {
            matches!(f.kind, flex_xfl::FilterKind::GradientGlow(_))
        } else if gradient_bevel > 0 {
            matches!(f.kind, flex_xfl::FilterKind::GradientBevel(_))
        } else if bevel > 0 {
            matches!(f.kind, flex_xfl::FilterKind::Bevel(_))
        } else if adjust > 0 {
            matches!(f.kind, flex_xfl::FilterKind::AdjustColor(_))
        } else if glow {
            matches!(f.kind, flex_xfl::FilterKind::Glow(_))
        } else if shadow {
            matches!(f.kind, flex_xfl::FilterKind::DropShadow(_))
        } else {
            matches!(f.kind, flex_xfl::FilterKind::Blur(_))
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
