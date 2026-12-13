#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "gradient ratios/alphas are 0..1 fractions rounded to bytes; matrices canvas-bounded like shape matrices"
)]
//! XFL gradient paint → SWF `FillStyle` conversion (slice M).
//!
//! Pinned from paired animtools/BreastExpPlus exports: the
//! gradient matrix carries the XFL `<Matrix>` linear part as-is
//! with tx/ty converted px→twips (×20, half-up — the shape-matrix
//! convention); stops map ratio 0..1→u8 (×255) and alpha 0..1→u8
//! (×255, missing alpha = opaque, missing color = black, as for
//! solids). Spread/interpolation default Pad/Rgb (all 208 paired
//! gradient fills; reflect/repeat/linearRGB occur only in the
//! unpaired EyeMakeup package and map by name). A radial with a
//! `focalPointRatio` becomes a focal gradient; the paired focal
//! point bytes do not round-trip from the XFL ratio (paired
//! −112/−256 and −113/256 vs ratio −114/255 — off by 1–2 units),
//! so focal shapes carry that precise residual.

use flex_xfl::{FillKind, GradientEntry, Matrix2d};

/// Java `Math.round` (half toward +inf), as in `xfl::twips`.
fn round_half_up(value: f64) -> i32 {
    (value + 0.5).floor() as i32
}

fn alpha_byte(alpha: Option<f64>) -> u8 {
    alpha.map_or(255, |a| (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn stop_color(entry: &GradientEntry) -> Option<swf::Color> {
    let (r, g, b) = match entry.color.as_deref() {
        Some(hex) => crate::xfl::parse_color(hex)?,
        None => (0, 0, 0),
    };
    Some(swf::Color {
        r,
        g,
        b,
        a: alpha_byte(entry.alpha),
    })
}

fn gradient_matrix(matrix: Option<Matrix2d>) -> swf::Matrix {
    let m = matrix.unwrap_or_default();
    swf::Matrix {
        a: swf::Fixed16::from_f64(m.a),
        b: swf::Fixed16::from_f64(m.b),
        c: swf::Fixed16::from_f64(m.c),
        d: swf::Fixed16::from_f64(m.d),
        tx: swf::Twips::new(round_half_up(m.tx * 20.0)),
        ty: swf::Twips::new(round_half_up(m.ty * 20.0)),
    }
}

fn gradient(
    spread_method: Option<&str>,
    interpolation_method: Option<&str>,
    matrix: Option<Matrix2d>,
    entries: &[GradientEntry],
) -> Option<swf::Gradient> {
    if entries.is_empty() {
        return None;
    }
    let spread = match spread_method {
        None | Some("pad") => swf::GradientSpread::Pad,
        Some("reflect") => swf::GradientSpread::Reflect,
        Some("repeat") => swf::GradientSpread::Repeat,
        _ => return None,
    };
    let interpolation = match interpolation_method {
        None | Some("rgb") => swf::GradientInterpolation::Rgb,
        Some("linearRGB") => swf::GradientInterpolation::LinearRgb,
        _ => return None,
    };
    let records = entries
        .iter()
        .map(|entry| {
            Some(swf::GradientRecord {
                ratio: round_half_up(entry.ratio.unwrap_or(0.0) * 255.0).clamp(0, 255) as u8,
                color: stop_color(entry)?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(swf::Gradient {
        matrix: gradient_matrix(matrix),
        spread,
        interpolation,
        records,
    })
}

/// Focal point quantization. Paired pins (animtools +
/// EyeMakeup exports): -114/255 -> -113/256, -113/255 ->
/// -112/256, -246/255 -> -245/256, -231/255 -> -230/256,
/// 127/255 -> 127/256, 67/255 -> 67/256. Rule fitting all:
/// byte = round(ratio*255), plus one step toward zero for
/// negative ratios (the exporter wrote (fp-1)/255 for
/// fp<0, fp/255 otherwise; round() absorbs the XFL decimal
/// string's last-digit rounding).
fn focal_quantized(ratio: f64) -> swf::Fixed8 {
    let scaled = (ratio * 255.0).round() as i32;
    let byte = if ratio < 0.0 { scaled + 1 } else { scaled };
    swf::Fixed8::from_f32(byte as f32 / 256.0)
}

/// Convert one XFL paint (fill or stroke) to a SWF fill style.
/// `None` gates shapes with paints outside the modeled forms.
#[must_use]
pub fn paint_fill(kind: &FillKind) -> Option<swf::FillStyle> {
    match kind {
        FillKind::Solid { color, alpha } => {
            let (r, g, b) = match color.as_deref() {
                Some(hex) => crate::xfl::parse_color(hex)?,
                None => (0, 0, 0),
            };
            Some(swf::FillStyle::Color(swf::Color {
                r,
                g,
                b,
                a: alpha_byte(*alpha),
            }))
        }
        FillKind::LinearGradient {
            spread_method,
            interpolation_method,
            matrix,
            entries,
        } => Some(swf::FillStyle::LinearGradient(gradient(
            spread_method.as_deref(),
            interpolation_method.as_deref(),
            *matrix,
            entries,
        )?)),
        FillKind::RadialGradient {
            spread_method,
            interpolation_method,
            focal_point_ratio,
            matrix,
            entries,
        } => {
            let grad = gradient(
                spread_method.as_deref(),
                interpolation_method.as_deref(),
                *matrix,
                entries,
            )?;
            Some(match focal_point_ratio {
                Some(ratio) => swf::FillStyle::FocalGradient {
                    gradient: grad,
                    focal_point: focal_quantized(*ratio),
                },
                None => swf::FillStyle::RadialGradient(grad),
            })
        }
        FillKind::Unknown(_) => None,
    }
}

/// Whether a converted fill carries any non-opaque alpha (the
/// DefineShape3+ RGBA requirement behind the version rule).
#[must_use]
pub fn fill_has_alpha(fill: &swf::FillStyle) -> bool {
    fn gradient_has_alpha(g: &swf::Gradient) -> bool {
        g.records.iter().any(|r| r.color.a != 255)
    }
    match fill {
        swf::FillStyle::Color(c) => c.a != 255,
        swf::FillStyle::LinearGradient(g) | swf::FillStyle::RadialGradient(g) => {
            gradient_has_alpha(g)
        }
        swf::FillStyle::FocalGradient { gradient, .. } => gradient_has_alpha(gradient),
        swf::FillStyle::Bitmap { .. } => false,
    }
}
