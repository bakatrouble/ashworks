#![allow(
    clippy::cast_precision_loss,
    reason = "matrix components are small authored decimals"
)]
//! Matrix decomposition for tween interpolation: slice-13
//! single-theta fast path (orthogonal, det>0) kept
//! bit-identical, Phoenix two-skew parts for other
//! invertible keys, and authored rotation direction/times
//! (`motionTweenRotate`/`motionTweenRotateTimes`).

use crate::xfl_tween::lerp;
use flex_xfl::{Frame, Matrix2d};

/// Decomposed keyframe matrix (orthogonal axes only).
pub(crate) struct Decomp {
    pub(crate) tx: f64,
    pub(crate) ty: f64,
    pub(crate) sx: f64,
    pub(crate) sy: f64,
    pub(crate) theta: f64,
}

/// Single-theta decompose (fast path); `None` gates collapsed,
/// reflected or skewed axes beyond relative tolerance.
pub(crate) fn decompose(m: &Matrix2d) -> Option<Decomp> {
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
pub(crate) fn angle_delta(from: f64, to: f64) -> f64 {
    const TAU: f64 = std::f64::consts::TAU;
    (to - from + std::f64::consts::PI).rem_euclid(TAU) - std::f64::consts::PI
}

/// Whether a matrix takes part in decomposed blending.
/// Phoenix two-skew parts (`transform_blend.cpp` takeApart;
/// reflection folds its sign into sy).
pub(crate) struct Parts {
    pub(crate) tx: f64,
    pub(crate) ty: f64,
    pub(crate) sx: f64,
    pub(crate) sy: f64,
    pub(crate) skew_x: f64,
    pub(crate) skew_y: f64,
}

/// Decompose any non-degenerate matrix; zero scale gates.
pub(crate) fn parts_of(m: &Matrix2d) -> Option<Parts> {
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
pub(crate) fn recompose(p: &Parts) -> Matrix2d {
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

/// Authored rotation direction for a classic tween span
/// (`motionTweenRotate` + `motionTweenRotateTimes`, Adobe
/// JSFL spellings). Clockwise is increasing theta (y-down).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RotationSpec {
    Auto,
    None,
    Clockwise(i32),
    CounterClockwise(i32),
}

/// Parse the rotation spec from frame attrs; `None` gates
/// (unknown value, malformed or negative times). Absent
/// rotate is Auto; absent times is 0. Times parse only for
/// directed values; Auto/None ignore them.
pub(crate) fn rotation_spec(frame: &Frame) -> Option<RotationSpec> {
    let Some(raw) = frame.raw_attrs.get("motionTweenRotate") else {
        return Some(RotationSpec::Auto);
    };
    match raw.as_str() {
        "auto" => Some(RotationSpec::Auto),
        "none" => Some(RotationSpec::None),
        "clockwise" | "counter-clockwise" => {
            let turns = match frame.raw_attrs.get("motionTweenRotateTimes") {
                None => 0,
                Some(v) => v.trim().parse::<i32>().ok()?,
            };
            if turns < 0 {
                return None;
            }
            Some(if raw == "clockwise" {
                RotationSpec::Clockwise(turns)
            } else {
                RotationSpec::CounterClockwise(turns)
            })
        }
        _ => None,
    }
}

/// Directed angle delta (Phoenix `blendAngle` Clockwise /
/// CounterClockwise): fmod-normalized into the authored
/// half-turn range plus turns*2pi in that direction.
fn directed_delta(from: f64, to: f64, spec: RotationSpec) -> f64 {
    const TAU: f64 = std::f64::consts::TAU;
    let delta = (to - from) % TAU;
    match spec {
        RotationSpec::Clockwise(turns) => {
            let d = if delta < 0.0 { delta + TAU } else { delta };
            d + f64::from(turns) * TAU
        }
        RotationSpec::CounterClockwise(turns) => {
            let d = if delta > 0.0 { delta - TAU } else { delta };
            d - f64::from(turns) * TAU
        }
        RotationSpec::Auto | RotationSpec::None => angle_delta(from, to),
    }
}

/// Skew blend under a rotation spec (Auto/None keep the
/// shortest path; admission of None is gated upstream).
fn blend_angle_directed(from: f64, to: f64, p: f64, spec: RotationSpec) -> f64 {
    match spec {
        RotationSpec::Auto | RotationSpec::None => blend_angle_auto(from, to, p),
        _ => from + directed_delta(from, to, spec) * p,
    }
}

/// Channel equality within authored-decimal tolerance.
pub(crate) fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12
}

/// Whether a matrix takes part in decomposed blending.
pub(crate) fn matrix_blendable(m: &Matrix2d) -> bool {
    decompose(m).is_some() || parts_of(m).is_some()
}

/// Interpolated matrix at progress `p` under the Auto
/// (shortest-path) rotation rule.
pub(crate) fn interpolate_matrix(start: &Matrix2d, end: &Matrix2d, p: f64) -> Option<Matrix2d> {
    interpolate_matrix_directed(start, end, p, RotationSpec::Auto)
}

/// Interpolated matrix at progress `p` under an authored
/// rotation spec: single-theta fast path when both keys
/// decompose that way, else Phoenix parts. Auto/None keep
/// the pre-existing shortest-path results bit-identically.
pub(crate) fn interpolate_matrix_directed(
    start: &Matrix2d,
    end: &Matrix2d,
    p: f64,
    spec: RotationSpec,
) -> Option<Matrix2d> {
    if let (Some(s), Some(e)) = (decompose(start), decompose(end)) {
        let sx = lerp(s.sx, e.sx, p);
        let sy = lerp(s.sy, e.sy, p);
        let theta = s.theta + directed_delta(s.theta, e.theta, spec) * p;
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
        skew_x: blend_angle_directed(s.skew_x, e.skew_x, p, spec),
        skew_y: blend_angle_directed(s.skew_y, e.skew_y, p, spec),
        tx: lerp(s.tx, e.tx, p),
        ty: lerp(s.ty, e.ty, p),
    }))
}
