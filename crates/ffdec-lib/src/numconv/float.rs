// SPDX-License-Identifier: LGPL-3.0-or-later
//! Float-side numeric conversion helpers of
//! [`super`]: saturating float-to-int casts, rounding,
//! exact equality, and count widenings to `f32`/`f64`.

/// Exact `f64` equality (copied coordinates, endpoint
/// parameters, degeneracy tests). Semantics are plain
/// `==`: `-0.0 == 0.0` and `NaN != NaN`.
#[must_use]
pub const fn exact_eq(a: f64, b: f64) -> bool {
    a == b
}

/// Exact `f32` equality (single-precision matrix
/// fields). Semantics are plain `==`.
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "exact equality is the intended test at every exact_eq_f32 call site"
)]
pub const fn exact_eq_f32(a: f32, b: f32) -> bool {
    a == b
}

/// Saturating float-to-`i32` cast with truncation
/// toward zero (Rust `as` semantics).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "float-to-int cast saturates (Rust `as` semantics)"
)]
pub const fn sat_i32(value: f64) -> i32 {
    value as i32
}

/// Saturating float-to-`i64` cast with truncation
/// toward zero (Rust `as` semantics).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "float-to-int cast saturates (Rust `as` semantics)"
)]
pub const fn sat_i64(value: f64) -> i64 {
    value as i64
}

/// Saturating float-to-`u32` cast with truncation
/// toward zero (Rust `as` semantics).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "float-to-unsigned cast saturates (Rust `as` semantics)"
)]
pub const fn sat_u32(value: f64) -> u32 {
    value as u32
}

/// Rust-rounding float to `i32`: round half away from
/// zero, then saturating cast.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "rounded value is integral; the saturating cast is the intended narrowing"
)]
pub fn round_to_i32(value: f64) -> i32 {
    value.round() as i32
}

/// Saturating float-to-`usize` cast with truncation
/// toward zero (Rust `as` semantics).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "float-to-unsigned cast saturates (Rust `as` semantics)"
)]
pub const fn sat_usize(value: f64) -> usize {
    value as usize
}

/// Saturating float-to-`u16` cast with truncation
/// toward zero (Rust `as` semantics).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "float-to-unsigned cast saturates (Rust `as` semantics)"
)]
pub const fn sat_u16(value: f64) -> u16 {
    value as u16
}

/// Saturating float-to-`u8` cast with truncation
/// toward zero (Rust `as` semantics).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "float-to-unsigned cast saturates (Rust `as` semantics)"
)]
pub const fn sat_u8(value: f64) -> u8 {
    value as u8
}

/// `Ordering` widened to its `i32` discriminant
/// (-1/0/1).
#[must_use]
pub const fn ordering_i32(value: std::cmp::Ordering) -> i32 {
    value as i32
}

/// Narrowing `f64` to `f32` (single-precision
/// parameters in the SWF fixed-point formats).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "double-to-single narrowing is the destination format precision"
)]
pub const fn narrow_f32(value: f64) -> f32 {
    value as f32
}

/// Count `usize` widened to `f32`.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "counts widen to single precision; loss above 2^24 is by design"
)]
pub const fn count_f32(value: usize) -> f32 {
    value as f32
}

/// Count `i32` widened to `f32`.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "counts widen to single precision; loss above 2^24 is by design"
)]
pub const fn count_f32_i32(value: i32) -> f32 {
    value as f32
}

/// Count `i64` widened to `f32`.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "longs widen to single precision; loss above 2^24 is by design"
)]
pub const fn count_f32_i64(value: i64) -> f32 {
    value as f32
}

/// Count `u32` widened to `f32`.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "counts widen to single precision; loss above 2^24 is by design"
)]
pub const fn count_f32_u32(value: u32) -> f32 {
    value as f32
}

/// Count/index `usize` widened to `f64` (values above
/// 2^53 lose integer precision by design of the
/// EcmaScript number format).
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "counts widen to double; precision loss above 2^53 is by design"
)]
pub const fn count_f64(value: usize) -> f64 {
    value as f64
}

/// Count `u32` widened to `f64` (exact for all `u32`
/// values, which stay below 2^53).
#[must_use]
pub const fn count_f64_u32(value: u32) -> f64 {
    value as f64
}

/// Count `i64` widened to `f64` (lossy above 2^53 by
/// design of the EcmaScript number format).
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "longs widen to double (lossy above 2^53 by design)"
)]
pub const fn count_f64_i64(value: i64) -> f64 {
    value as f64
}

/// Count `u64` widened to `f64` (lossy above 2^53 by
/// design of the EcmaScript number format).
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "counts widen to double (lossy above 2^53 by design)"
)]
pub const fn count_f64_u64(value: u64) -> f64 {
    value as f64
}

/// Validated finite ratio in `0.0..=1.0` (tween
/// alpha/ratio values, checked once at construction).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ratio(f64);

impl Ratio {
    /// Validates finiteness and the `0.0..=1.0` range.
    #[must_use]
    pub fn new(value: f64) -> Option<Self> {
        if value.is_finite() && (0.0..=1.0).contains(&value) {
            Some(Self(value))
        } else {
            None
        }
    }

    /// The validated value.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }

    /// Rounded index on the `0..=255` scale.
    #[must_use]
    pub fn scaled255(self) -> i32 {
        round_to_i32(self.0 * 255.0)
    }
}

/// Count `i32` widened to `f64` (exact for all `i32`
/// values, which stay below 2^53 in magnitude).
#[must_use]
pub const fn count_f64_i32(value: i32) -> f64 {
    value as f64
}
