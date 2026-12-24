//! Modern `motion object` span lowering (bounded subset):
//! `AnimationCore` property curves for position/scale/
//! rotation/skew evaluated per frame into placements over
//! the span-start element. Shapes follow FFDec's
//! `MotionTweenDetector` writer measurements of native
//! publishes: `Motion_X/Y` are displacement from the span
//! start position, `Scale_X/Y` absolute percentages,
//! `Rotation_Z` the X-axis angle in degrees, `Skew_X` the
//! Y-minus-X axis angle difference (`Skew_Y` constant 0);
//! keyframes are cubic beziers in the (time, value) plane, TimeMaps
//! remap progress (f81 waves, f82 colors, f84 filters in
//! `xfl_filter_curves`).
#![expect(
    clippy::cast_precision_loss,
    reason = "frame indices are u16-bounded by timeline_tags before the frame loop"
)]

use crate::xfl_decompose::{Parts, parts_of, recompose};
use crate::xfl_timemap::{time_map_progress, time_map_supported};
use ash_xfl::{ElementKind, Frame, Layer, MotionObject, MotionProperty, TimeMap, TimelineElement};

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

#[expect(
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

/// Filter curves supported when start/end lists match
/// kind-for-kind, single entry of the family per element.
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

pub(crate) fn frame_time(mo: &MotionObject, time: f64, fps: f64) -> f64 {
    time / mo.time_scale * fps
}

#[expect(clippy::option_option, reason = "outer gates, inner = absent property")]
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

/// True when every enabled linear-transform
/// property (Scale/Rotation/Skew_X) is absent or
/// constant-valued (all anchors and handle values
/// equal), so L(t) cannot vary over the span.
fn transform_channels_constant(mo: &MotionObject) -> bool {
    mo.properties
        .iter()
        .filter(|p| p.enabled)
        .filter(|p| {
            matches!(
                p.id.as_str(),
                "Scale_X" | "Scale_Y" | "Rotation_Z" | "Skew_X"
            )
        })
        .all(|p| {
            let Some(first) = p.keyframes.first() else {
                return false;
            };
            let v = first.anchor;
            v.is_finite()
                && p.keyframes.iter().all(|k| {
                    k.anchor.to_bits() == v.to_bits()
                        && k.previous.1.to_bits() == v.to_bits()
                        && k.next.1.to_bits() == v.to_bits()
                })
        })
}

/// Validate one motion-object span (see module doc for
/// the bounded subset; everything else gates).
pub(crate) fn validate_motion_object_span(layer: &Layer, frame: &Frame) -> Option<()> {
    if frame.duration == 0 {
        return None;
    }
    let mo = frame.motion_object.as_ref()?;
    let settings = &mo.settings;
    if settings.orient_to_path.abs() > 0.0 || settings.xform_pt_z_offset_px.abs() > 0.0 {
        return None;
    }
    // Nonzero transform-point pct admits only with
    // absent/constant linear channels : inert-at-publish and pivot-about-point
    // models coincide when L(t) is constant.
    let pct_nonzero =
        settings.xform_pt_x_offset_pct.abs() > 0.0 || settings.xform_pt_y_offset_pct.abs() > 0.0;
    if pct_nonzero
        && !(settings.xform_pt_x_offset_pct.is_finite()
            && settings.xform_pt_y_offset_pct.is_finite()
            && transform_channels_constant(mo))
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
            && !prop.id.starts_with("AdjColor_")
            && !prop.id.starts_with("Bevel_")
            && !prop.id.starts_with("GradientGlow_")
            && !prop.id.starts_with("GradientBevel_")
        {
            return None;
        }
        // Unevaluated filter channels may carry no
        // keyframes (constant `value` attr only); the
        // start filter supplies their value all span.
        // Evaluated channels without keyframes gate.
        if prop.keyframes.is_empty()
            && (!crate::xfl_filter_support::filter_family_prop(&prop.id)
                || crate::xfl_filter_support::evaluated_filter_prop(&prop.id))
        {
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
    let end = layer.frames.iter().find(|f| f.index == end_index);
    // A motion span may run to the timeline end with no end
    // keyframe (FFDec motion spans consume their endpoint
    // sample): the curves then define the whole span over
    // the start elements, and filter support checks the
    // start elements against themselves.
    if !filter_curves_supported(mo, frame, end.unwrap_or(frame)) {
        return None;
    }
    let Some(end) = end else {
        if frame
            .elements
            .iter()
            .any(|e| e.kind != ElementKind::SymbolInstance)
        {
            return None;
        }
        return Some(());
    };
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

use crate::xfl_filter_curves::{apply_filter_curves, filter_curves_supported};

fn evaluated_color(
    mo: &MotionObject,
    element: &TimelineElement,
    t: f64,
    s: f64,
    fps: f64,
) -> ash_xfl::InstanceColor {
    let (t_frames, span_frames) = (t, s);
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
    // Reflected starts admit: parts_of
    // folds det<0 into sy<0, and authored Scale_Y
    // percents are signed in the FFDec write form.
    let base = parts_of(&element.matrix.unwrap_or_default())?;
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
    // FFDec fit validation bounds: sx<=0 or sy==0 gate;
    // signed sy (reflection) evaluates.
    if !(sx > 0.0 && sy.abs() > 0.0 && sx.is_finite() && sy.is_finite()) {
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
    if color != ash_xfl::InstanceColor::default() || element.color.is_some() {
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
