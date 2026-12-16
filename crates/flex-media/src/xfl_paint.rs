//! Morph style-table blending (Phoenix `morphedShape` /
//! `blendFillContents` / `blendStrokes`, `shape_tween.cpp`):
//! first keyframe's table by index, solids lerp per channel,
//! equal-kind gradients lerp stops + decomposed matrix,
//! unknown paints clone. None defaults match gradient
//! lowering (`xfl_gradient`): spread pad, interp rgb, matrix
//! identity, ratio 0, color black, alpha opaque, focal 0.

use crate::xfl_tween::lerp;
use flex_xfl::{
    FillKind, FillStyleEntry, GradientEntry, Matrix2d, ShapeInterior, StrokeStyleEntry,
};

/// Spread key with the lowering default (None = pad).
fn spread_key(s: Option<&str>) -> &str {
    s.unwrap_or("pad")
}

/// Interpolation key with the lowering default (None = rgb).
fn interp_key(s: Option<&str>) -> &str {
    s.unwrap_or("rgb")
}

/// Gradient morph compatibility: normalized spread/interp
/// equal (Phoenix keeps the start's — we gate differing
/// values loudly), equal stop counts, blendable matrices.
/// Shared gradient fields (spread, interp, matrix, stops).
type GradientFields<'k> = (
    &'k Option<String>,
    &'k Option<String>,
    Option<Matrix2d>,
    &'k [GradientEntry],
);

fn gradient_fields(kind: &FillKind) -> Option<GradientFields<'_>> {
    match kind {
        FillKind::LinearGradient {
            spread_method,
            interpolation_method,
            matrix,
            entries,
        }
        | FillKind::RadialGradient {
            spread_method,
            interpolation_method,
            matrix,
            entries,
            ..
        } => Some((spread_method, interpolation_method, *matrix, entries)),
        _ => None,
    }
}

fn gradient_compatible(a: &FillKind, b: &FillKind) -> bool {
    match (gradient_fields(a), gradient_fields(b)) {
        (Some((sa, ia, ma, ea)), Some((sb, ib, mb, eb))) => {
            spread_key(sa.as_deref()) == spread_key(sb.as_deref())
                && interp_key(ia.as_deref()) == interp_key(ib.as_deref())
                && ea.len() == eb.len()
                && crate::xfl_tween::matrix_blendable(&ma.unwrap_or_default())
                && crate::xfl_tween::matrix_blendable(&mb.unwrap_or_default())
        }
        _ => false,
    }
}

/// Per-kind morph compatibility for one fill/stroke paint:
/// solids and equal-kind gradients blend; unknown paints
/// must match exactly.
fn paint_compatible(a: &FillKind, b: &FillKind) -> bool {
    match (a, b) {
        (FillKind::Solid { .. }, FillKind::Solid { .. }) => true,
        (FillKind::LinearGradient { .. }, FillKind::LinearGradient { .. })
        | (FillKind::RadialGradient { .. }, FillKind::RadialGradient { .. }) => {
            gradient_compatible(a, b)
        }
        (FillKind::Unknown(x), FillKind::Unknown(y)) => x == y,
        _ => false,
    }
}

/// Whether two interiors' style tables can morph: same
/// counts and indices, compatible paints per entry, equal
/// stroke attrs (weight may differ — it lerps).
pub(crate) fn styles_compatible(s: &ShapeInterior, e: &ShapeInterior) -> bool {
    s.fills.len() == e.fills.len()
        && s.strokes.len() == e.strokes.len()
        && s.fills
            .iter()
            .zip(&e.fills)
            .all(|(a, b)| a.index == b.index && paint_compatible(&a.fill, &b.fill))
        && s.strokes.iter().zip(&e.strokes).all(|(a, b)| {
            a.index == b.index
                && a.stroke_raw_attrs == b.stroke_raw_attrs
                && paint_compatible(&a.paint, &b.paint)
        })
}

/// Rounded byte mix (Phoenix `mixByte`, `shape_tween.cpp:31`).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "value clamped to 0..=255 before casting"
)]
fn mix_byte(a: u8, b: u8, p: f64) -> u8 {
    lerp(f64::from(a), f64::from(b), p)
        .round()
        .clamp(0.0, 255.0) as u8
}

/// Blended `#RRGGBB` (None = black, the lowering default;
/// both absent stays absent). Outer None gates an
/// unparseable authored color.
#[allow(
    clippy::option_option,
    reason = "outer None gates; inner None preserves authored absence"
)]
fn blend_color(ca: Option<&str>, cb: Option<&str>, p: f64) -> Option<Option<String>> {
    if ca.is_none() && cb.is_none() {
        return Some(None);
    }
    let rgb = |c: Option<&str>| -> Option<(u8, u8, u8)> {
        match c {
            None => Some((0, 0, 0)),
            Some(hex) => crate::xfl::parse_color(hex),
        }
    };
    let (ra, ga, ba) = rgb(ca)?;
    let (rb, gb, bb) = rgb(cb)?;
    Some(Some(format!(
        "#{:02X}{:02X}{:02X}",
        mix_byte(ra, rb, p),
        mix_byte(ga, gb, p),
        mix_byte(ba, bb, p)
    )))
}

/// Blended alpha (None = opaque, the lowering default).
fn blend_alpha(aa: Option<f64>, ab: Option<f64>, p: f64) -> Option<f64> {
    match (aa, ab) {
        (None, None) => None,
        _ => Some(lerp(aa.unwrap_or(1.0), ab.unwrap_or(1.0), p)),
    }
}

/// Blended gradient matrix (Phoenix `blendTransforms` Auto:
/// decomposed scale/skew/translation blend; here the
/// slice-13 single-theta decompose — skewed/reflected
/// gradient matrices gate). None = identity (lowering).
/// Outer None gates a non-decomposable matrix.
#[allow(
    clippy::option_option,
    reason = "outer None gates; inner None preserves authored absence"
)]
fn blend_gradient_matrix(
    a: Option<Matrix2d>,
    b: Option<Matrix2d>,
    p: f64,
) -> Option<Option<Matrix2d>> {
    match (a, b) {
        (None, None) => Some(None),
        _ => Some(Some(crate::xfl_tween::interpolate_matrix(
            &a.unwrap_or_default(),
            &b.unwrap_or_default(),
            p,
        )?)),
    }
}

/// Blended gradient stop (Phoenix `blendEntries`): ratio
/// lerps (None = 0.0, the lowering default), color/alpha
/// mix like solids; start raw attrs kept.
fn blend_entry(a: &GradientEntry, b: &GradientEntry, p: f64) -> Option<GradientEntry> {
    let mut entry = a.clone();
    entry.ratio = match (a.ratio, b.ratio) {
        (None, None) => None,
        _ => Some(lerp(a.ratio.unwrap_or(0.0), b.ratio.unwrap_or(0.0), p)),
    };
    entry.color = blend_color(a.color.as_deref(), b.color.as_deref(), p)?;
    entry.alpha = blend_alpha(a.alpha, b.alpha, p);
    Some(entry)
}

/// Blended paint: solids and equal-kind gradients lerp;
/// identical others clone the start (Phoenix
/// `blendFillContents`).
fn blend_paint(a: &FillKind, b: &FillKind, p: f64) -> Option<FillKind> {
    match (a, b) {
        (
            FillKind::Solid {
                color: ca,
                alpha: aa,
            },
            FillKind::Solid {
                color: cb,
                alpha: ab,
            },
        ) => Some(FillKind::Solid {
            color: blend_color(ca.as_deref(), cb.as_deref(), p)?,
            alpha: blend_alpha(*aa, *ab, p),
        }),
        (
            FillKind::LinearGradient {
                spread_method: sa,
                interpolation_method: ia,
                matrix: ma,
                entries: ea,
            },
            FillKind::LinearGradient {
                matrix: mb,
                entries: eb,
                ..
            },
        ) => {
            let entries = ea
                .iter()
                .zip(eb)
                .map(|(x, y)| blend_entry(x, y, p))
                .collect::<Option<Vec<_>>>()?;
            Some(FillKind::LinearGradient {
                spread_method: sa.clone(),
                interpolation_method: ia.clone(),
                matrix: blend_gradient_matrix(*ma, *mb, p)?,
                entries,
            })
        }
        (
            FillKind::RadialGradient {
                spread_method: sa,
                interpolation_method: ia,
                focal_point_ratio: fa,
                matrix: ma,
                entries: ea,
            },
            FillKind::RadialGradient {
                focal_point_ratio: fb,
                matrix: mb,
                entries: eb,
                ..
            },
        ) => {
            let entries = ea
                .iter()
                .zip(eb)
                .map(|(x, y)| blend_entry(x, y, p))
                .collect::<Option<Vec<_>>>()?;
            // Focal lerps with None = 0.0 (plain radial).
            let focal_point_ratio = match (fa, fb) {
                (None, None) => None,
                _ => Some(lerp(fa.unwrap_or(0.0), fb.unwrap_or(0.0), p)),
            };
            Some(FillKind::RadialGradient {
                spread_method: sa.clone(),
                interpolation_method: ia.clone(),
                focal_point_ratio,
                matrix: blend_gradient_matrix(*ma, *mb, p)?,
                entries,
            })
        }
        _ if a == b => Some(a.clone()),
        _ => None,
    }
}

/// Blended style tables (first keyframe's entries by index,
/// each blended with the end's; Phoenix `morphedShape`).
pub(crate) fn blend_styles(
    s: &ShapeInterior,
    e: &ShapeInterior,
    p: f64,
) -> Option<(Vec<FillStyleEntry>, Vec<StrokeStyleEntry>)> {
    let mut fills = Vec::with_capacity(s.fills.len());
    for (a, b) in s.fills.iter().zip(&e.fills) {
        let mut entry = a.clone();
        entry.fill = blend_paint(&a.fill, &b.fill, p)?;
        fills.push(entry);
    }
    let mut strokes = Vec::with_capacity(s.strokes.len());
    for (a, b) in s.strokes.iter().zip(&e.strokes) {
        let mut entry = a.clone();
        entry.weight = match (a.weight, b.weight) {
            (None, None) => None,
            _ => Some(lerp(a.weight.unwrap_or(1.0), b.weight.unwrap_or(1.0), p)),
        };
        entry.paint = blend_paint(&a.paint, &b.paint, p)?;
        strokes.push(entry);
    }
    Some((fills, strokes))
}
