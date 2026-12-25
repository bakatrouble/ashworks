//! Tween lowering: `tweenType="motion"` spans on symbol
//! instances interpolate decomposed matrix/color channels;
//! `shape`/`classic` spans on shapes/groups morph identical-
//! structure outlines point-wise (Flash bakes per-frame shapes;
//! FFDec `MorphShapeTween` requires equal curve counts/kinds).
//! Both share eased progress `p = t - (acceleration/100)*t*(1-t)`
//! (FFDec `ClassicTweenDetector`: XFL acceleration negates SWF
//! ease). Orthogonal det>0 keys take the single-theta fast
//! path; other invertible keys blend Phoenix two-skew parts.
//! Modern `motion object` spans, mismatched structures,
//! malformed hints and singular/zero-scale keys gate loudly.
#![expect(
    clippy::cast_precision_loss,
    reason = "frame indices are u16-bounded by timeline_tags before the frame loop"
)]

use crate::xfl_decompose::{
    RotationSpec, angle_delta, decompose, interpolate_matrix_directed, parts_of, rotation_spec,
    same,
};
use ash_xfl::{ElementKind, Frame, InstanceColor, Layer, TimelineElement};

pub(crate) fn lerp(start: f64, end: f64, p: f64) -> f64 {
    start + (end - start) * p
}

fn channel(start: Option<f64>, end: Option<f64>, default: f64, p: f64) -> f64 {
    lerp(start.unwrap_or(default), end.unwrap_or(default), p)
}

/// Interpolated color transform; absent on both keys stays absent.
fn interpolate_color(
    start: Option<&InstanceColor>,
    end: Option<&InstanceColor>,
    p: f64,
) -> Option<InstanceColor> {
    let (start, end) = match (start, end) {
        (None, None) => return None,
        (Some(s), Some(e)) => (s, e),
        (Some(s), None) => (s, s),
        (None, Some(e)) => (e, e),
    };
    Some(InstanceColor {
        red_multiplier: Some(channel(start.red_multiplier, end.red_multiplier, 1.0, p)),
        green_multiplier: Some(channel(
            start.green_multiplier,
            end.green_multiplier,
            1.0,
            p,
        )),
        blue_multiplier: Some(channel(start.blue_multiplier, end.blue_multiplier, 1.0, p)),
        alpha_multiplier: Some(channel(
            start.alpha_multiplier,
            end.alpha_multiplier,
            1.0,
            p,
        )),
        red_offset: Some(channel(start.red_offset, end.red_offset, 0.0, p)),
        green_offset: Some(channel(start.green_offset, end.green_offset, 0.0, p)),
        blue_offset: Some(channel(start.blue_offset, end.blue_offset, 0.0, p)),
        alpha_offset: Some(channel(start.alpha_offset, end.alpha_offset, 0.0, p)),
        raw_attrs: std::collections::BTreeMap::new(),
    })
}

/// Eased progress for authored `acceleration` (absent = linear;
/// out-of-range or unparseable gates).
fn acceleration(frame: &Frame) -> Option<f64> {
    match frame.raw_attrs.get("acceleration") {
        None => Some(0.0),
        Some(raw) => {
            let value: f64 = raw.trim().parse().ok()?;
            (value.is_finite() && value.abs() <= 100.0).then_some(value)
        }
    }
}

/// Shared progress at `frame_index` inside a motion span:
/// `t - (acceleration/100)*t*(1-t)` (XFL acceleration is the
/// negation of the SWF ease coefficient).
pub(crate) fn span_progress(frame: &Frame, frame_index: usize) -> Option<f64> {
    let span = f64::from(frame.duration);
    if span <= 0.0 {
        return None;
    }
    let t = (frame_index as f64 - frame.index as f64) / span;
    let accel = acceleration(frame)?;
    Some(t - accel / 100.0 * t * (1.0 - t))
}

/// The end keyframe and progress when `frame_index` is strictly
/// inside the motion span starting at `frame`; `None` elsewhere
/// (start/end keyframes place their authored elements as-is).
pub(crate) fn tween_interpolation<'x>(
    layer: &'x Layer,
    frame: &Frame,
    frame_index: usize,
) -> Option<(&'x Frame, f64)> {
    let kind = frame.tween_type.as_deref();
    if !matches!(kind, Some("motion" | "shape" | "classic")) || frame_index <= frame.index {
        return None;
    }
    let end_index = frame.index + frame.duration as usize;
    if frame_index >= end_index {
        return None;
    }
    let end = layer.frames.iter().find(|f| f.index == end_index)?;
    Some((end, span_progress(frame, frame_index)?))
}

/// The element to place at `frame_index`: the authored element,
/// or its tween interpolation when inside a motion span.
pub(crate) fn placed_element<'x>(
    layer: &'x Layer,
    frame: &'x Frame,
    frame_index: usize,
    element_index: usize,
    element: &'x TimelineElement,
    fps: f64,
) -> Option<&'x TimelineElement> {
    // Motion-object spans evaluate property curves, not a
    // shared classic progress; boundaries place authored.
    if frame.tween_type.as_deref() == Some("motion object") {
        let end_index = frame.index + frame.duration as usize;
        if frame_index <= frame.index || frame_index >= end_index {
            return Some(element);
        }
        return crate::xfl_motion_object::motion_object_element(frame, element, frame_index, fps);
    }
    match tween_interpolation(layer, frame, frame_index) {
        Some((end, progress)) if frame.has_morph_hints => crate::xfl_hints::hinted_element(
            element,
            &end.elements[element_index],
            progress,
            &frame.morph_hints,
        ),
        Some((end, progress)) => {
            let end_element = &end.elements[element_index];
            if element.kind != ElementKind::SymbolInstance
                && !crate::xfl_morph::identical_structure(element, end_element)
            {
                // Unhinted differing structures: automatic pairing
                // (leftover plans with empty hints).
                crate::xfl_hints::hinted_element(element, end_element, progress, &[])
            } else {
                // Rotation direction/times thread only into
                // symbol-instance interpolation (gradients and
                // morphs keep the Auto rule).
                let spec = if element.kind == ElementKind::SymbolInstance {
                    rotation_spec(frame)?
                } else {
                    RotationSpec::Auto
                };
                interpolated_element(element, end_element, progress, spec)
            }
        }
        None => Some(element),
    }
}

/// Synthetic element for an intermediate span frame (leaked,
/// like the dynamic-text initial HTML; bounded by span frames):
/// symbol instances interpolate matrix/color; shapes/groups
/// morph their outlines point-wise.
pub(crate) fn interpolated_element(
    start: &TimelineElement,
    end: &TimelineElement,
    progress: f64,
    spec: RotationSpec,
) -> Option<&'static TimelineElement> {
    if start.kind == ElementKind::SymbolInstance {
        let mut element = start.clone();
        element.matrix = Some(interpolate_matrix_directed(
            &start.matrix.unwrap_or_default(),
            &end.matrix.unwrap_or_default(),
            progress,
            spec,
        )?);
        element.color = interpolate_color(start.color.as_ref(), end.color.as_ref(), progress);
        return Some(Box::leak(Box::new(element)));
    }
    Some(Box::leak(Box::new(crate::xfl_morph::morph_element(
        start, end, progress,
    )?)))
}

pub(crate) fn validate_pair(
    start: &TimelineElement,
    end: &TimelineElement,
    scale_attr: Option<&str>,
    spec: RotationSpec,
) -> Option<()> {
    if start.kind != ElementKind::SymbolInstance || end.kind != ElementKind::SymbolInstance {
        return None;
    }
    if start.library_item_ref != end.library_item_ref
        || start.name != end.name
        || start.filters != end.filters
        || start.raw_attrs.get("blendMode") != end.raw_attrs.get("blendMode")
        || start.raw_attrs.get("cacheAsBitmap") != end.raw_attrs.get("cacheAsBitmap")
    {
        return None;
    }
    let start_m = start.matrix.unwrap_or_default();
    let end_m = end.matrix.unwrap_or_default();
    if let (Some(s), Some(e)) = (decompose(&start_m), decompose(&end_m)) {
        if scale_attr == Some("false") && (!same(s.sx, e.sx) || !same(s.sy, e.sy)) {
            return None;
        }
        // `none` admits only unchanged orientation (where the
        // decomposed blend coincides with entry lerp);
        // directed specs admit any delta.
        if spec == RotationSpec::None && !same(angle_delta(s.theta, e.theta), 0.0) {
            return None;
        }
        return Some(());
    }
    // Reflected/skewed keys: same gates over Phoenix parts.
    let s = parts_of(&start_m)?;
    let e = parts_of(&end_m)?;
    if scale_attr == Some("false") && (!same(s.sx, e.sx) || !same(s.sy, e.sy)) {
        return None;
    }
    if spec == RotationSpec::None
        && (!same(angle_delta(s.skew_x, e.skew_x), 0.0)
            || !same(angle_delta(s.skew_y, e.skew_y), 0.0))
    {
        return None;
    }
    Some(())
}

/// Shape/classic-span instance self-pair: both ends are
/// the same symbol instance (`validate_pair` identity:
/// library ref, name, filters, blend/cache, matrix gates)
/// with non-gated graphic-loop specs at both ends (specs
/// may differ; Plain needs no variant carriage, bakeable
/// specs bake per frame). Each frame's variant is
/// computed from the placed element's own attrs:
/// interior frames place the matrix-interpolated clone
/// of the start element (start spec verbatim), the end
/// keyframe places the authored end element (end spec)
/// with span_start at the span frame — the
/// plain-placement computation for that element. Gated
/// specs and every other morph pair keep the landed
/// gates.
pub(crate) fn looped_self_pair(
    start: &TimelineElement,
    end: &TimelineElement,
    scale_attr: Option<&str>,
    spec: RotationSpec,
) -> bool {
    use crate::xfl_blend::AuthoredGraphicLoop;
    if start.kind != ElementKind::SymbolInstance
        || end.kind != ElementKind::SymbolInstance
        || validate_pair(start, end, scale_attr, spec).is_none()
    {
        return false;
    }
    crate::xfl_blend::authored_graphic_loop(start) != AuthoredGraphicLoop::Gated
        && crate::xfl_blend::authored_graphic_loop(end) != AuthoredGraphicLoop::Gated
}

fn validate_span(layer: &Layer, frame: &Frame) -> Option<()> {
    if frame.duration == 0 {
        return None;
    }
    acceleration(frame)?;
    let end_index = frame.index + frame.duration as usize;
    let end = layer.frames.iter().find(|f| f.index == end_index)?;
    if frame.elements.len() != end.elements.len() {
        return None;
    }
    let morph = frame.tween_type.as_deref() != Some("motion");
    // The end frame may carry the NEXT span's hints
    // (chained shape tweens keep the endpoint as the
    // start of another tween, MorphShapeTween.java:371):
    // those hints are validated with that span; this
    // span interpolates from the start frame's hints.
    let scale_attr = frame.raw_attrs.get("motionTweenScale").map(String::as_str);
    // Rotation spec parses (and gates malformed) only on
    // motion spans; morph spans ignore the attrs.
    let spec = if morph {
        RotationSpec::Auto
    } else {
        rotation_spec(frame)?
    };
    for (start, end_element) in frame.elements.iter().zip(&end.elements) {
        if morph && frame.has_morph_hints {
            crate::xfl_hints::validate_hinted_pair(start, end_element, &frame.morph_hints)?;
        } else if morph
            && matches!(frame.tween_type.as_deref(), Some("shape" | "classic"))
            && looped_self_pair(start, end_element, scale_attr, spec)
        {
            // Looped self-pair: admitted via the clone path.
        } else if morph
            && matches!(frame.tween_type.as_deref(), Some("shape" | "classic"))
            && start.kind == ElementKind::SymbolInstance
            && end_element.kind == ElementKind::SymbolInstance
        {
            // Top-level instance pair not admitted above
            // (gated spec or scale-gated): decisive gate,
            // never the morph arm's scale-free path.
            return None;
        } else if morph && crate::xfl_morph::validate_morph_pair(start, end_element).is_none() {
            // Differing structures without hints: automatic pairing
            // under the retained invertible-matrix/style gates.
            crate::xfl_leftover::validate_automatic_pair(start, end_element)?;
        } else if morph {
            // Identical structures keep the indexwise path.
        } else {
            validate_pair(start, end_element, scale_attr, spec)?;
        }
    }
    Some(())
}

/// Validate every tween in the flattened layers: `motion`
/// spans must be well-formed symbol-instance tweens,
/// `shape`/`classic` spans well-formed morphs; `none`/absent
/// is a plain frame; any other authored kind gates.
pub(crate) fn validate_tweens(layers: &[&Layer]) -> Option<()> {
    for layer in layers {
        for frame in &layer.frames {
            match frame.tween_type.as_deref() {
                None | Some("none") => {}
                Some("motion" | "shape" | "classic") => validate_span(layer, frame)?,
                Some("motion object") => {
                    crate::xfl_motion_object::validate_motion_object_span(layer, frame)?;
                }
                Some(_) => return None,
            }
        }
    }
    Some(())
}
