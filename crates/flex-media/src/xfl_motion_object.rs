//! Modern `motion object` span lowering (bounded subset):
//! `AnimationCore` property curves for position/scale/
//! rotation/skew evaluated per frame into placements over
//! the span-start element. Shapes follow FFDec's
//! `MotionTweenDetector` writer measurements of native
//! publishes: `Motion_X/Y` are displacement from the span
//! start position, `Scale_X/Y` absolute percentages,
//! `Rotation_Z` the X-axis angle in degrees, `Skew_X` the
//! Y-minus-X axis angle difference (`Skew_Y` constant 0);
//! keyframes are cubic beziers in the (time, value) plane
//! and TimeMaps remap normalized progress with the
//! `NativeTimeMap.progress` formulas (incl. wave
//! easings f81, color curves f82, filter curves f84
//! in `xfl_filter_curves`).
#![allow(
    clippy::cast_precision_loss,
    reason = "frame indices are u16-bounded by timeline_tags before the frame loop"
)]

use crate::xfl_decompose::{Parts, parts_of, recompose};
use crate::xfl_timemap::{time_map_progress, time_map_supported};
use flex_xfl::{ElementKind, Frame, Layer, MotionObject, MotionProperty, TimeMap, TimelineElement};

const COLOR_PCT_IDS: [&str; 4] = [
    "AdvClr_R_Pct",
    "AdvClr_G_Pct",
    "AdvClr_B_Pct",
    "AdvClr_A_Pct",
];
const COLOR_OFFSET_IDS: [&str; 4] = [
    "AdvClr_R_Offset",
    "AdvClr_G_Offset",
    "AdvClr_B_Offset",
    "AdvClr_A_Offset",
];

const TRANSFORM_IDS: [&str; 6] = [
    "Motion_X",
    "Motion_Y",
    "Scale_X",
    "Scale_Y",
    "Rotation_Z",
    "Skew_X",
];

#[allow(
    clippy::option_option,
    reason = "outer None gates; inner None = no TimeMap applies"
)]
pub(crate) fn effective_time_map<'m>(
    mo: &'m MotionObject,
    prop: &MotionProperty,
) -> Option<Option<&'m TimeMap>> {
    if prop.ignore_time_map == Some(true) {
        return Some(None);
    }
    match prop.time_map_index {
        Some(index) => mo.time_maps.get(index).map(Some),
        None if prop.ignore_time_map == Some(false) => None,
        None => Some(None),
    }
}

/// Blur filter curves (FFDec FilterTweenDetector
/// Blur numeric channels Blur_BlurX/Blur_BlurY):
/// supported only when start/end filter lists match
/// kind-for-kind with a single Blur entry each, and
/// present Blur_* curves are the only Blur_ props.
fn filter_curves_supported(mo: &MotionObject, frame: &Frame, end: &Frame) -> bool {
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
    if blur + glow + shadow == 0 {
        return true;
    }
    // One filter family per span; ids limited to the
    // landed channel sets (FilterTweenDetector tables).
    let families = [blur > 0, glow > 0, shadow > 0]
        .iter()
        .filter(|b| **b)
        .count();
    if families != 1 {
        return false;
    }
    let allowed = |id: &str| {
        matches!(
            id,
            "Blur_BlurX"
                | "Blur_BlurY"
                | "Glow_BlurX"
                | "Glow_BlurY"
                | "Glow_Strength"
                | "Glow_Color"
                | "DropShadow_BlurX"
                | "DropShadow_BlurY"
                | "DropShadow_Strength"
                | "DropShadow_Angle"
                | "DropShadow_Distance"
                | "DropShadow_Color"
        )
    };
    if !props
        .iter()
        .filter(|id| {
            id.starts_with("Blur_") || id.starts_with("Glow_") || id.starts_with("DropShadow_")
        })
        .all(|id| allowed(id))
    {
        return false;
    }
    let kind_ok = |f: &flex_xfl::FilterEntry, glow: bool, shadow: bool| {
        if glow {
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
pub(crate) fn frame_time(mo: &MotionObject, time: f64, fps: f64) -> f64 {
    time / mo.time_scale * fps
}

/// Evaluate one property at span-relative frame `t_frames`
/// (cubic bezier in the time/value plane; handles are
/// keyframe-relative time offsets). Flat past the ends.
fn eval_property(
    mo: &MotionObject,
    prop: &MotionProperty,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> Option<f64> {
    let map = effective_time_map(mo, prop)?;
    let t = match map {
        Some(map) => time_map_progress(map, t_frames / span_frames) * span_frames,

        None => t_frames,
    };
    let keys = &prop.keyframes;
    let times: Vec<f64> = keys.iter().map(|k| frame_time(mo, k.time, fps)).collect();
    if t <= times[0] {
        return Some(keys[0].anchor);
    }
    let last = keys.len() - 1;
    if t >= times[last] {
        return Some(keys[last].anchor);
    }
    let seg = times.partition_point(|&x| x <= t) - 1;
    let (a, b) = (&keys[seg], &keys[seg + 1]);
    let (x0, x3) = (times[seg], times[seg + 1]);
    let x1 = x0 + frame_time(mo, a.next.0, fps);
    let x2 = x3 + frame_time(mo, b.previous.0, fps);
    if !(x0 <= x1 && x1 <= x2 && x2 <= x3) {
        return None;
    }
    // Bisection on the monotonic time cubic.
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for _ in 0..48 {
        let mid = lo.midpoint(hi);
        if cubic(x0, x1, x2, x3, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(cubic(
        a.anchor,
        a.next.1,
        b.previous.1,
        b.anchor,
        lo.midpoint(hi),
    ))
}

fn cubic(p0: f64, p1: f64, p2: f64, p3: f64, u: f64) -> f64 {
    let v = 1.0 - u;
    v * v * v * p0 + 3.0 * v * v * u * p1 + 3.0 * v * u * u * p2 + u * u * u * p3
}

pub(crate) fn property<'m>(mo: &'m MotionObject, id: &str) -> Option<&'m MotionProperty> {
    mo.properties.iter().find(|p| p.enabled && p.id == id)
}

#[allow(
    clippy::option_option,
    reason = "outer None gates; inner None = property absent"
)]
pub(crate) fn evaluated(
    mo: &MotionObject,
    id: &str,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> Option<Option<f64>> {
    match property(mo, id) {
        None => Some(None),
        Some(prop) => eval_property(mo, prop, t_frames, span_frames, fps).map(Some),
    }
}

/// Validate one motion-object span (see module doc for
/// the bounded subset; everything else gates).
pub(crate) fn validate_motion_object_span(layer: &Layer, frame: &Frame) -> Option<()> {
    if frame.duration == 0 {
        return None;
    }
    let mo = frame.motion_object.as_ref()?;
    let settings = &mo.settings;
    if settings.orient_to_path.abs() > 0.0
        || settings.xform_pt_x_offset_pct.abs() > 0.0
        || settings.xform_pt_y_offset_pct.abs() > 0.0
        || settings.xform_pt_z_offset_px.abs() > 0.0
    {
        return None;
    }
    for prop in mo.properties.iter().filter(|p| p.enabled) {
        let map = effective_time_map(mo, prop)?;
        if let Some(map) = map
            && !time_map_supported(map)
        {
            return None;
        }
        if prop.id == "Skew_Y" {
            // Constant-zero only (the FFDec canonical form);
            // motion comes through Skew_X.
            if !prop
                .keyframes
                .iter()
                .all(|k| k.anchor == 0.0 && k.previous.1 == 0.0 && k.next.1 == 0.0)
            {
                return None;
            }
            continue;
        }
        if !TRANSFORM_IDS.contains(&prop.id.as_str())
            && !COLOR_PCT_IDS.contains(&prop.id.as_str())
            && !COLOR_OFFSET_IDS.contains(&prop.id.as_str())
            && prop.id != "Alpha_Amount"
            && !prop.id.starts_with("Blur_")
            && !prop.id.starts_with("Glow_")
            && !prop.id.starts_with("DropShadow_")
        {
            return None;
        }
        if prop.keyframes.is_empty() {
            return None;
        }
        let mut prev_time = f64::NEG_INFINITY;
        for keyframe in &prop.keyframes {
            if keyframe.time <= prev_time {
                return None;
            }
            prev_time = keyframe.time;
        }
    }
    let end_index = frame.index + frame.duration as usize;
    let end = layer.frames.iter().find(|f| f.index == end_index)?;
    if !filter_curves_supported(mo, frame, end) {
        return None;
    }
    if frame.elements.len() != end.elements.len() {
        return None;
    }
    for (start, end_element) in frame.elements.iter().zip(&end.elements) {
        if start.kind != ElementKind::SymbolInstance || start.color != end_element.color {
            return None;
        }
        crate::xfl_tween::validate_pair(
            start,
            end_element,
            None,
            crate::xfl_decompose::RotationSpec::Auto,
        )?;
    }
    Some(())
}

/// CS6 whole-percent quantization (MotionTweenDetector:349-356).
pub(crate) fn quantize_percent(v: f64) -> f64 {
    let whole = v.floor().clamp(0.0, 100.0);
    (whole * 256.0 / 100.0).round() / 256.0
}

use crate::xfl_filter_curves::apply_filter_curves;

fn evaluated_color(
    mo: &MotionObject,
    element: &TimelineElement,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> flex_xfl::InstanceColor {
    let mut color = element.color.clone().unwrap_or_default();
    let pct = |id: &str| evaluated(mo, id, t_frames, span_frames, fps);
    let off = |id: &str| evaluated(mo, id, t_frames, span_frames, fps);
    for (id, slot) in [
        ("AdvClr_R_Pct", &mut color.red_multiplier),
        ("AdvClr_G_Pct", &mut color.green_multiplier),
        ("AdvClr_B_Pct", &mut color.blue_multiplier),
        ("AdvClr_A_Pct", &mut color.alpha_multiplier),
    ] {
        if let Some(Some(v)) = pct(id) {
            *slot = Some(quantize_percent(v));
        }
    }
    if let Some(Some(a)) = pct("Alpha_Amount") {
        color.alpha_multiplier = Some(quantize_percent(a));
    }
    for (id, slot) in [
        ("AdvClr_R_Offset", &mut color.red_offset),
        ("AdvClr_G_Offset", &mut color.green_offset),
        ("AdvClr_B_Offset", &mut color.blue_offset),
        ("AdvClr_A_Offset", &mut color.alpha_offset),
    ] {
        if let Some(Some(v)) = off(id) {
            *slot = Some(v);
        }
    }
    color
}

pub(crate) fn motion_object_element<'x>(
    frame: &Frame,
    element: &'x TimelineElement,
    frame_index: usize,
    fps: f64,
) -> Option<&'x TimelineElement> {
    if element.kind != ElementKind::SymbolInstance {
        return None;
    }
    let mo = frame.motion_object.as_ref()?;
    if !fps.is_finite() || fps <= 0.0 || frame.duration == 0 {
        return None;
    }
    let base = parts_of(&element.matrix.unwrap_or_default())?;
    if base.sy < 0.0 {
        return None;
    }
    let t_frames = (frame_index - frame.index) as f64;
    let span_frames = f64::from(frame.duration);
    let sx = match evaluated(mo, "Scale_X", t_frames, span_frames, fps)? {
        Some(pct) => pct / 100.0,
        None => base.sx,
    };
    let sy = match evaluated(mo, "Scale_Y", t_frames, span_frames, fps)? {
        Some(pct) => pct / 100.0,
        None => base.sy,
    };
    if !(sx > 0.0 && sy > 0.0 && sx.is_finite() && sy.is_finite()) {
        return None;
    }
    let theta_x = match evaluated(mo, "Rotation_Z", t_frames, span_frames, fps)? {
        Some(deg) => deg.to_radians(),
        None => base.skew_y,
    };
    let theta_y = match evaluated(mo, "Skew_X", t_frames, span_frames, fps)? {
        Some(deg) => theta_x + deg.to_radians(),
        None => base.skew_y,
    };
    let tx = base.tx + evaluated(mo, "Motion_X", t_frames, span_frames, fps)?.unwrap_or(0.0);
    let ty = base.ty + evaluated(mo, "Motion_Y", t_frames, span_frames, fps)?.unwrap_or(0.0);
    let mut placed = element.clone();
    apply_filter_curves(mo, &mut placed, t_frames, span_frames, fps)?;
    let color = evaluated_color(mo, element, t_frames, span_frames, fps);
    if color != flex_xfl::InstanceColor::default() || element.color.is_some() {
        placed.color = Some(color);
    }
    placed.matrix = Some(recompose(&Parts {
        tx,
        ty,
        sx,
        sy,
        skew_x: theta_y,
        skew_y: theta_x,
    }));
    Some(Box::leak(Box::new(placed)))
}
