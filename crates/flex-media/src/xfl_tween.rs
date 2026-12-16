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
#![allow(
    clippy::cast_precision_loss,
    reason = "frame indices are u16-bounded by timeline_tags before the frame loop"
)]

use flex_xfl::{ElementKind, Frame, InstanceColor, Layer, Matrix2d, TimelineElement};

/// Decomposed keyframe matrix (orthogonal axes only).
struct Decomp {
    tx: f64,
    ty: f64,
    sx: f64,
    sy: f64,
    theta: f64,
}

/// Single-theta decompose (fast path); `None` gates collapsed,
/// reflected or skewed axes beyond relative tolerance.
fn decompose(m: &Matrix2d) -> Option<Decomp> {
    let det = m.a * m.d - m.b * m.c;
    if !det.is_finite() || det <= 0.0 {
        return None;
    }
    let sx = m.a.hypot(m.b);
    let sy = m.c.hypot(m.d);
    if sx == 0.0 || sy == 0.0 {
        return None;
    }
    if (m.a * m.c + m.b * m.d).abs() > 4.0 / 65536.0 * sx * sy {
        return None;
    }
    Some(Decomp {
        tx: m.tx,
        ty: m.ty,
        sx,
        sy,
        theta: m.b.atan2(m.a),
    })
}

/// Shortest-path signed angle delta from `from` to `to`.
fn angle_delta(from: f64, to: f64) -> f64 {
    const TAU: f64 = std::f64::consts::TAU;
    (to - from + std::f64::consts::PI).rem_euclid(TAU) - std::f64::consts::PI
}

/// Channel equality within authored-decimal tolerance.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12
}

pub(crate) fn lerp(start: f64, end: f64, p: f64) -> f64 {
    start + (end - start) * p
}

/// Whether a matrix takes part in decomposed blending.
/// Phoenix two-skew parts (`transform_blend.cpp` takeApart;
/// reflection folds its sign into sy).
struct Parts {
    tx: f64,
    ty: f64,
    sx: f64,
    sy: f64,
    skew_x: f64,
    skew_y: f64,
}

/// Decompose any non-degenerate matrix; zero scale gates.
fn parts_of(m: &Matrix2d) -> Option<Parts> {
    if !(m.a.is_finite()
        && m.b.is_finite()
        && m.c.is_finite()
        && m.d.is_finite()
        && m.tx.is_finite()
        && m.ty.is_finite())
    {
        return None;
    }
    let sx = m.a.hypot(m.b);
    let sy_raw = m.c.hypot(m.d);
    if sx == 0.0 || sy_raw == 0.0 || !sx.is_finite() || !sy_raw.is_finite() {
        return None;
    }
    let det = m.a * m.d - m.b * m.c;
    let (sy, skew_x) = if det < 0.0 {
        (-sy_raw, m.c.atan2(-m.d))
    } else {
        (sy_raw, (-m.c).atan2(m.d))
    };
    Some(Parts {
        tx: m.tx,
        ty: m.ty,
        sx,
        sy,
        skew_x,
        skew_y: m.b.atan2(m.a),
    })
}

/// Recompose parts (Phoenix `putTogether`).
fn recompose(p: &Parts) -> Matrix2d {
    Matrix2d {
        a: p.sx * p.skew_y.cos(),
        b: p.sx * p.skew_y.sin(),
        c: -p.sy * p.skew_x.sin(),
        d: p.sy * p.skew_x.cos(),
        tx: p.tx,
        ty: p.ty,
    }
}

/// Phoenix `blendAngle` Auto (fmod delta; exact pi stays +pi).
fn blend_angle_auto(from: f64, to: f64, p: f64) -> f64 {
    const TAU: f64 = std::f64::consts::TAU;
    let mut delta = (to - from) % TAU;
    if delta > std::f64::consts::PI {
        delta -= TAU;
    } else if delta < -std::f64::consts::PI {
        delta += TAU;
    }
    from + delta * p
}

/// Whether a matrix takes part in decomposed blending.
pub(crate) fn matrix_blendable(m: &Matrix2d) -> bool {
    decompose(m).is_some() || parts_of(m).is_some()
}

/// Interpolated matrix at progress `p`: single-theta fast
/// path when both keys decompose that way, else Phoenix parts.
pub(crate) fn interpolate_matrix(start: &Matrix2d, end: &Matrix2d, p: f64) -> Option<Matrix2d> {
    if let (Some(s), Some(e)) = (decompose(start), decompose(end)) {
        let sx = lerp(s.sx, e.sx, p);
        let sy = lerp(s.sy, e.sy, p);
        let theta = s.theta + angle_delta(s.theta, e.theta) * p;
        return Some(Matrix2d {
            a: sx * theta.cos(),
            b: sx * theta.sin(),
            c: -sy * theta.sin(),
            d: sy * theta.cos(),
            tx: lerp(s.tx, e.tx, p),
            ty: lerp(s.ty, e.ty, p),
        });
    }
    let s = parts_of(start)?;
    let e = parts_of(end)?;
    Some(recompose(&Parts {
        sx: lerp(s.sx, e.sx, p),
        sy: lerp(s.sy, e.sy, p),
        skew_x: blend_angle_auto(s.skew_x, e.skew_x, p),
        skew_y: blend_angle_auto(s.skew_y, e.skew_y, p),
        tx: lerp(s.tx, e.tx, p),
        ty: lerp(s.ty, e.ty, p),
    }))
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
fn span_progress(frame: &Frame, frame_index: usize) -> Option<f64> {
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
) -> Option<&'x TimelineElement> {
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
                interpolated_element(element, end_element, progress)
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
) -> Option<&'static TimelineElement> {
    if start.kind == ElementKind::SymbolInstance {
        let mut element = start.clone();
        element.matrix = Some(interpolate_matrix(
            &start.matrix.unwrap_or_default(),
            &end.matrix.unwrap_or_default(),
            progress,
        )?);
        element.color = interpolate_color(start.color.as_ref(), end.color.as_ref(), progress);
        return Some(Box::leak(Box::new(element)));
    }
    Some(Box::leak(Box::new(crate::xfl_morph::morph_element(
        start, end, progress,
    )?)))
}

fn validate_pair(
    start: &TimelineElement,
    end: &TimelineElement,
    scale_attr: Option<&str>,
    rotate_attr: Option<&str>,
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
        if rotate_attr.is_some_and(|r| r != "auto") && !same(angle_delta(s.theta, e.theta), 0.0) {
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
    if rotate_attr.is_some_and(|r| r != "auto")
        && (!same(angle_delta(s.skew_x, e.skew_x), 0.0)
            || !same(angle_delta(s.skew_y, e.skew_y), 0.0))
    {
        return None;
    }
    Some(())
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
    if morph && end.has_morph_hints {
        return None;
    }
    let scale_attr = frame.raw_attrs.get("motionTweenScale").map(String::as_str);
    let rotate_attr = frame.raw_attrs.get("motionTweenRotate").map(String::as_str);
    for (start, end_element) in frame.elements.iter().zip(&end.elements) {
        if morph && frame.has_morph_hints {
            crate::xfl_hints::validate_hinted_pair(start, end_element, &frame.morph_hints)?;
        } else if morph && crate::xfl_morph::validate_morph_pair(start, end_element).is_none() {
            // Differing structures without hints: automatic pairing
            // under the retained invertible-matrix/style gates.
            crate::xfl_leftover::validate_automatic_pair(start, end_element)?;
        } else if morph {
            // Identical structures keep the indexwise path.
        } else {
            validate_pair(start, end_element, scale_attr, rotate_attr)?;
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
                Some(_) => return None,
            }
        }
    }
    Some(())
}
