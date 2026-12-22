// SPDX-License-Identifier: LGPL-3.0-or-later
//! Applying detected tweens to collapsed
//! depth frames (Java XML rewrite lines
//! 198-250 + compatible-layer rule 255-295,
//! model form).

use std::collections::{HashMap, HashSet};

use ash_xfl::{Frame as XflFrame, Matrix2d};

use super::classic_tween_detector::{DetectedKind, DetectedTween, detect_tweens};
use crate::flash::xfl::converter::timeline::KEY_MODE_CLASSIC_TWEEN;
use crate::flash::xfl::converter::timeline::KEY_MODE_MOTION_TWEEN;
use crate::flash::xfl::converter::timeline::KEY_MODE_NORMAL;

/// Apply tween detection to collapsed depth
/// frames (Java XML rewrite, lines 198-250):
/// classic spans become one `tweenType="motion"`
/// frame (endpoint kept as keyframe); motion
/// spans become `tweenType="motion object"`
/// frames carrying the `MotionObject` payload
/// (endpoint consumed, held remainder kept);
/// the compatible-layer rule drops motion
/// spans when classic tweens share the layer.
/// Returns frames unchanged when quality is 0,
/// there are fewer than 4 samples, or the
/// budget is exhausted.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub fn apply_classic_tweens<S: std::hash::BuildHasher, T: std::hash::BuildHasher>(
    frames: Vec<XflFrame>,
    instance_starts: &HashSet<i32, S>,
    quality: i32,
    frame_rate: f64,
    registration_points: &HashMap<String, (f64, f64), T>,
) -> Vec<XflFrame> {
    if quality == 0 || frames.len() < 4 {
        return frames;
    }
    let Ok(mut tweens) = detect_tweens(
        &frames,
        instance_starts,
        quality,
        frame_rate,
        registration_points,
    ) else {
        return frames;
    };
    if tweens.is_empty() {
        return frames;
    }
    // Compatible-layer rule (Java lines 255-295):
    // a layer mixing motion-object spans with
    // classic tweens keeps the classic tweens
    // and restores the original samples for
    // modern spans.
    let has_motion = tweens
        .iter()
        .any(|tween| matches!(tween.kind, DetectedKind::Motion { .. }));
    let has_classic = tweens
        .iter()
        .any(|tween| matches!(tween.kind, DetectedKind::Classic { .. }));
    // Shape-tween frames already applied to this layer count as
    // classic-side spans for the compatible-layer rule (Java checks
    // `tweenType="shape"` in the same result string).
    let has_shape = frames
        .iter()
        .any(|frame| frame.tween_type.as_deref() == Some("shape"));
    if has_motion && (has_classic || has_shape) {
        tweens.retain(|tween| matches!(tween.kind, DetectedKind::Classic { .. }));
    }
    let by_start: HashMap<usize, DetectedTween> = tweens
        .iter()
        .map(|tween| (tween.start, tween.clone()))
        .collect();
    let mut out: Vec<XflFrame> = Vec::with_capacity(frames.len());
    let mut i = 0_usize;
    while i < frames.len() {
        let Some(tween) = by_start.get(&i) else {
            out.push(frames[i].clone());
            i += 1;
            continue;
        };
        match &tween.kind {
            DetectedKind::Classic { acceleration } => {
                let mut frame = frames[i].clone();
                frame.duration =
                    u32::try_from(frames[tween.end].index - frames[i].index).unwrap_or(u32::MAX);
                frame.tween_type = Some("motion".to_string());
                frame
                    .raw_attrs
                    .insert("keyMode".to_string(), KEY_MODE_CLASSIC_TWEEN.to_string());
                frame
                    .raw_attrs
                    .insert("acceleration".to_string(), acceleration.to_string());
                frame
                    .raw_attrs
                    .insert("motionTweenScale".to_string(), "true".to_string());
                let rotated = |f: &XflFrame| -> bool {
                    f.elements
                        .first()
                        .and_then(|e| e.matrix)
                        .is_some_and(|m: Matrix2d| m.b != 0.0 || m.c != 0.0)
                };
                if rotated(&frames[i]) || rotated(&frames[tween.end]) {
                    frame
                        .raw_attrs
                        .insert("motionTweenRotate".to_string(), "auto".to_string());
                }
                out.push(frame);
                i = tween.end; // Keep the endpoint as a keyframe.
            }
            DetectedKind::Motion { object } => {
                // Duration from AnimationCore duration (ms -> frames,
                // Java lines 201-206: (lastTime+1000)/1000).
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "whole-frame duration from millisecond span"
                )]
                let duration = (object.duration / 1000.0) as u32;
                let mut frame = frames[i].clone();
                frame.duration = duration;
                frame.tween_type = Some("motion object".to_string());
                frame
                    .raw_attrs
                    .insert("keyMode".to_string(), KEY_MODE_MOTION_TWEEN.to_string());
                frame
                    .raw_attrs
                    .insert("isMotionObject".to_string(), "true".to_string());
                frame.raw_attrs.insert(
                    "visibleAnimationKeyframes".to_string(),
                    "2097151".to_string(),
                );
                frame
                    .raw_attrs
                    .insert("motionTweenRotate".to_string(), "none".to_string());
                frame
                    .raw_attrs
                    .insert("motionTweenScale".to_string(), "false".to_string());
                frame.motion_object = Some(object.clone());
                let endpoint = &frames[tween.end];
                let remaining_hold = (endpoint.index
                    + usize::try_from(endpoint.duration).unwrap_or(usize::MAX))
                .saturating_sub(frames[i].index + duration as usize);
                out.push(frame);
                if remaining_hold > 0 {
                    let mut hold = endpoint.clone();
                    hold.index = frames[i].index + duration as usize;
                    hold.duration = u32::try_from(remaining_hold).unwrap_or(u32::MAX);
                    hold.tween_type = None;
                    hold.raw_attrs
                        .insert("keyMode".to_string(), KEY_MODE_NORMAL.to_string());
                    hold.motion_object = None;
                    out.push(hold);
                }
                i = tween.end + 1; // Motion spans consume the endpoint.
            }
        }
    }
    out
}
