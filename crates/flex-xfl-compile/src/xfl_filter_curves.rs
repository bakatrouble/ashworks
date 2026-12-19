//! Motion-object filter curve evaluation
//! (follow-up 84): Glow/DropShadow/Blur numeric +
//! packed-color channels into the placed clone's
//! filter entries (FFDec FilterTweenDetector).

use crate::xfl_motion_object::{effective_time_map, evaluated, property};
use crate::xfl_timemap::time_map_progress;
use flex_xfl::{MotionObject, TimelineElement};

pub(crate) use crate::xfl_filter_support::filter_curves_supported;

fn frame_time(mo: &MotionObject, time: f64, fps: f64) -> f64 {
    time / mo.time_scale * fps
}

#[allow(clippy::option_option, reason = "outer gates, inner = absent property")]
pub(crate) fn evaluated_packed_color(
    mo: &MotionObject,
    id: &str,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> Option<Option<u32>> {
    let Some(prop) = property(mo, id) else {
        return Some(None);
    };
    let t = match effective_time_map(mo, prop)? {
        Some(map) => time_map_progress(map, t_frames / span_frames) * span_frames,
        None => t_frames,
    };
    let mut current: Option<u32> = None;
    for key in &prop.keyframes {
        if frame_time(mo, key.time, fps) <= t {
            current = key.color_value;
        } else {
            break;
        }
    }
    if current.is_none() {
        current = prop.keyframes.first().and_then(|k| k.color_value);
    }
    Some(current)
}

type GradientGolden = (Vec<u32>, Vec<u8>);

#[allow(clippy::option_option, reason = "outer gates, inner = absent property")]
fn evaluated_gradient(
    mo: &MotionObject,
    id: &str,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> Option<Option<GradientGolden>> {
    let Some(prop) = property(mo, id) else {
        return Some(None);
    };
    let t = match effective_time_map(mo, prop)? {
        Some(map) => time_map_progress(map, t_frames / span_frames) * span_frames,
        None => t_frames,
    };
    let mut current: Option<GradientGolden> = None;
    for key in &prop.keyframes {
        if frame_time(mo, key.time, fps) <= t {
            current = match (&key.gradient_colors, &key.gradient_indexes) {
                (Some(colors), Some(indexes)) => Some((colors.clone(), indexes.clone())),
                _ => None,
            };
        } else {
            break;
        }
    }
    if current.is_none() {
        current = prop.keyframes.first().and_then(|key| {
            match (&key.gradient_colors, &key.gradient_indexes) {
                (Some(colors), Some(indexes)) => Some((colors.clone(), indexes.clone())),
                _ => None,
            }
        });
    }
    Some(current)
}

#[allow(clippy::unnecessary_wraps, reason = "gate propagation shape")]
fn apply_gradient(
    mo: &MotionObject,
    data: &mut flex_xfl::GradientFilterData,
    prefix: &str,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> Option<()> {
    let id = |suffix: &str| format!("{prefix}_{suffix}");
    if let Some(v) = ev(mo, &id("BlurX"), t_frames, span_frames, fps)? {
        data.blur_x = Some(v);
    }
    if let Some(v) = ev(mo, &id("BlurY"), t_frames, span_frames, fps)? {
        data.blur_y = Some(v);
    }
    if let Some(v) = ev(mo, &id("Strength"), t_frames, span_frames, fps)? {
        data.strength = Some(v.floor().max(0.0) / 100.0);
    }
    if let Some(v) = ev(mo, &id("Angle"), t_frames, span_frames, fps)? {
        data.angle = Some(v);
    }
    if let Some(v) = ev(mo, &id("Distance"), t_frames, span_frames, fps)? {
        data.distance = Some(v);
    }
    if let Some((colors, indexes)) =
        evaluated_gradient(mo, &id("Gradient"), t_frames, span_frames, fps)?
    {
        if colors.len() != data.entries.len() || colors.len() != indexes.len() {
            return None;
        }
        for (entry, (&packed, &ratio)) in data.entries.iter_mut().zip(colors.iter().zip(&indexes)) {
            entry.color = Some(format!("#{:06X}", packed & 0xFF_FFFF));
            entry.alpha = Some(f64::from((packed >> 24) as u8) / 255.0);
            entry.ratio = Some(f64::from(ratio) / 255.0);
        }
    }
    Some(())
}

pub(crate) fn apply_filter_curves(
    mo: &MotionObject,
    placed: &mut TimelineElement,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> Option<()> {
    for entry in &mut placed.filters {
        match &mut entry.kind {
            flex_xfl::FilterKind::Blur(data) => apply_blur(mo, data, t_frames, span_frames, fps)?,
            flex_xfl::FilterKind::Glow(data) => apply_glow(mo, data, t_frames, span_frames, fps)?,
            flex_xfl::FilterKind::Bevel(data) => {
                apply_bevel(mo, data, t_frames, span_frames, fps)?;
            }
            flex_xfl::FilterKind::GradientGlow(data) => {
                apply_gradient(mo, data, "GradientGlow", t_frames, span_frames, fps)?;
            }
            flex_xfl::FilterKind::GradientBevel(data) => {
                apply_gradient(mo, data, "GradientBevel", t_frames, span_frames, fps)?;
            }
            flex_xfl::FilterKind::AdjustColor(data) => {
                apply_adjust(mo, data, t_frames, span_frames, fps)?;
            }
            flex_xfl::FilterKind::DropShadow(data) => {
                apply_shadow(mo, data, t_frames, span_frames, fps)?;
            }
            flex_xfl::FilterKind::Unknown(_) => {}
        }
    }
    Some(())
}

#[allow(clippy::option_option, reason = "outer gates, inner = absent property")]
fn ev(mo: &MotionObject, id: &str, t: f64, s: f64, fps: f64) -> Option<Option<f64>> {
    evaluated(mo, id, t, s, fps)
}

#[allow(clippy::unnecessary_wraps, reason = "gate propagation shape")]
fn apply_adjust(
    mo: &MotionObject,
    data: &mut flex_xfl::AdjustColorData,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> Option<()> {
    if let Some(v) = ev(mo, "AdjColor_Brightness", t_frames, span_frames, fps)? {
        data.brightness = Some(v);
    }
    if let Some(v) = ev(mo, "AdjColor_Contrast", t_frames, span_frames, fps)? {
        data.contrast = Some(v);
    }
    if let Some(v) = ev(mo, "AdjColor_Saturation", t_frames, span_frames, fps)? {
        data.saturation = Some(v);
    }
    if let Some(v) = ev(mo, "AdjColor_Hue", t_frames, span_frames, fps)? {
        data.hue = Some(v);
    }
    Some(())
}

#[allow(clippy::unnecessary_wraps, reason = "gate propagation shape")]
fn apply_bevel(
    mo: &MotionObject,
    data: &mut flex_xfl::BevelData,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> Option<()> {
    if let Some(v) = ev(mo, "Bevel_BlurX", t_frames, span_frames, fps)? {
        data.blur_x = Some(v);
    }
    if let Some(v) = ev(mo, "Bevel_BlurY", t_frames, span_frames, fps)? {
        data.blur_y = Some(v);
    }
    if let Some(v) = ev(mo, "Bevel_Strength", t_frames, span_frames, fps)? {
        data.strength = Some(v.floor().max(0.0) / 100.0);
    }
    if let Some(v) = ev(mo, "Bevel_Angle", t_frames, span_frames, fps)? {
        data.angle = Some(v);
    }
    if let Some(v) = ev(mo, "Bevel_Distance", t_frames, span_frames, fps)? {
        data.distance = Some(v);
    }
    if let Some(packed) =
        evaluated_packed_color(mo, "Bevel_HilightColor", t_frames, span_frames, fps)?
    {
        data.highlight_color = Some(format!("#{:06X}", packed & 0xFF_FFFF));
        data.highlight_alpha = Some(f64::from((packed >> 24) as u8) / 255.0);
    }
    if let Some(packed) =
        evaluated_packed_color(mo, "Bevel_ShadowColor", t_frames, span_frames, fps)?
    {
        data.shadow_color = Some(format!("#{:06X}", packed & 0xFF_FFFF));
        data.shadow_alpha = Some(f64::from((packed >> 24) as u8) / 255.0);
    }
    Some(())
}

fn apply_blur(
    mo: &MotionObject,
    data: &mut flex_xfl::BlurData,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> Option<()> {
    if let Some(v) = ev(mo, "Blur_BlurX", t_frames, span_frames, fps)? {
        data.blur_x = Some(v);
    }
    if let Some(v) = ev(mo, "Blur_BlurY", t_frames, span_frames, fps)? {
        data.blur_y = Some(v);
    }
    Some(())
}

#[allow(clippy::unnecessary_wraps, reason = "gate propagation shape")]
fn apply_glow(
    mo: &MotionObject,
    data: &mut flex_xfl::GlowData,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> Option<()> {
    if let Some(v) = ev(mo, "Glow_BlurX", t_frames, span_frames, fps)? {
        data.blur_x = Some(v);
    }
    if let Some(v) = ev(mo, "Glow_BlurY", t_frames, span_frames, fps)? {
        data.blur_y = Some(v);
    }
    if let Some(v) = ev(mo, "Glow_Strength", t_frames, span_frames, fps)? {
        data.strength = Some(v.floor().max(0.0) / 100.0);
    }
    if let Some(packed) = evaluated_packed_color(mo, "Glow_Color", t_frames, span_frames, fps)? {
        data.color = Some(format!("#{:06X}", packed & 0xFF_FFFF));
        data.alpha = Some(f64::from((packed >> 24) as u8) / 255.0);
    }
    Some(())
}

#[allow(clippy::unnecessary_wraps, reason = "gate propagation shape")]
fn apply_shadow(
    mo: &MotionObject,
    data: &mut flex_xfl::DropShadowData,
    t_frames: f64,
    span_frames: f64,
    fps: f64,
) -> Option<()> {
    if let Some(v) = ev(mo, "DropShadow_BlurX", t_frames, span_frames, fps)? {
        data.blur_x = Some(v);
    }
    if let Some(v) = ev(mo, "DropShadow_BlurY", t_frames, span_frames, fps)? {
        data.blur_y = Some(v);
    }
    if let Some(v) = ev(mo, "DropShadow_Strength", t_frames, span_frames, fps)? {
        data.strength = Some(v.floor().max(0.0) / 100.0);
    }
    if let Some(v) = ev(mo, "DropShadow_Angle", t_frames, span_frames, fps)? {
        data.angle = Some(v);
    }
    if let Some(v) = ev(mo, "DropShadow_Distance", t_frames, span_frames, fps)? {
        data.distance = Some(v);
    }
    if let Some(packed) =
        evaluated_packed_color(mo, "DropShadow_Color", t_frames, span_frames, fps)?
    {
        data.color = Some(format!("#{:06X}", packed & 0xFF_FFFF));
        data.alpha = Some(f64::from((packed >> 24) as u8) / 255.0);
    }
    Some(())
}
