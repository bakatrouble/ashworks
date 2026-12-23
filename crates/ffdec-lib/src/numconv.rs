// SPDX-License-Identifier: LGPL-3.0-or-later
//! Central numeric conversion helpers: the handful of
//! cast/comparison shapes the port needs, each with its
//! own conversion semantics stated once here instead of
//! per-call-site attributes.

/// Exact `f64` equality (copied coordinates, endpoint
/// parameters, degeneracy tests). Semantics are plain
/// `==`: `-0.0 == 0.0` and `NaN != NaN`.
#[must_use]
pub const fn exact_eq(a: f64, b: f64) -> bool {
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

/// Wrapping narrowing of an `i64` bit pattern to `i32`
/// (low 32 bits, Java `(int)` cast semantics).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low 32 bits (Java `(int)` cast semantics)"
)]
pub const fn wrap_i32(value: i64) -> i32 {
    value as i32
}

/// Wrapping narrowing of a `usize` bit pattern to
/// `i32` (low 32 bits).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "wrapping narrowing keeps the low 32 bits of the count/index value"
)]
pub const fn wrap_i32_usize(value: usize) -> i32 {
    value as i32
}

/// Wrapping narrowing of a `u64` bit pattern to
/// `i32` (low 32 bits).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low 32 bits of the hash/bit pattern"
)]
pub const fn wrap_i32_u64(value: u64) -> i32 {
    value as i32
}

/// Wrapping reinterpretation of a `u32` bit pattern
/// as `i32`.
#[must_use]
#[expect(
    clippy::cast_possible_wrap,
    reason = "bit pattern is reinterpreted signed; the sign bit is data"
)]
pub const fn wrap_i32_u32(value: u32) -> i32 {
    value as i32
}

/// Wrapping reinterpretation of a `u64` bit pattern
/// as `i64`.
#[must_use]
#[expect(
    clippy::cast_possible_wrap,
    reason = "bit pattern is reinterpreted signed; the sign bit is data"
)]
pub const fn wrap_i64_u64(value: u64) -> i64 {
    value as i64
}

/// Wrapping narrowing of a `usize` bit pattern to
/// `i64`.
#[must_use]
#[expect(
    clippy::cast_possible_wrap,
    reason = "wrapping narrowing keeps the low 64 bits of the count/index value"
)]
pub const fn wrap_i64_usize(value: usize) -> i64 {
    value as i64
}

/// Wrapping reinterpretation of an `i64` bit pattern
/// as `u64`.
#[must_use]
#[expect(
    clippy::cast_sign_loss,
    reason = "bit pattern is reinterpreted unsigned; the sign bit is data"
)]
pub const fn wrap_u64_i64(value: i64) -> u64 {
    value as u64
}

/// Wrapping narrowing of a `u64` bit pattern to
/// `u32` (low 32 bits).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low 32 bits of the seed/hash value"
)]
pub const fn wrap_u32_u64(value: u64) -> u32 {
    value as u32
}

/// Wrapping reinterpretation of an `i32` bit pattern
/// as `u32`.
#[must_use]
#[expect(
    clippy::cast_sign_loss,
    reason = "bit pattern is reinterpreted unsigned; the sign bit is data"
)]
pub const fn wrap_u32(value: i32) -> u32 {
    value as u32
}

/// Wrapping narrowing of a `usize` bit pattern to
/// `u32` (low 32 bits).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low 32 bits of the count/index value"
)]
pub const fn wrap_u32_usize(value: usize) -> u32 {
    value as u32
}

/// Wrapping reinterpretation of an `i64` bit pattern
/// as `u32` (low 32 bits).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "bit pattern is reinterpreted unsigned low bits as data"
)]
pub const fn wrap_u32_i64(value: i64) -> u32 {
    value as u32
}

/// Wrapping reinterpretation of an `i64` bit pattern
/// as `usize`.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "bit pattern is reinterpreted as a count/index value"
)]
pub const fn wrap_usize_i64(value: i64) -> usize {
    value as usize
}

/// Wrapping reinterpretation of an `i32` bit pattern
/// as `usize`.
#[must_use]
#[expect(
    clippy::cast_sign_loss,
    reason = "bit pattern is reinterpreted as a count/index value; negatives wrap"
)]
pub const fn wrap_usize_i32(value: i32) -> usize {
    value as usize
}

/// Wrapping narrowing of a `u64` bit pattern to
/// `usize`.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low bits of the count/index value"
)]
pub const fn wrap_usize_u64(value: u64) -> usize {
    value as usize
}

/// Wrapping reinterpretation of an `isize` bit pattern
/// as `usize`.
#[must_use]
#[expect(
    clippy::cast_sign_loss,
    reason = "bit pattern is reinterpreted as a count/index value; negatives wrap"
)]
pub const fn wrap_usize_isize(value: isize) -> usize {
    value as usize
}

/// Widening `u32` to `usize` (exact on 64-bit
/// targets; narrowing on 32-bit ones).
#[must_use]
pub const fn wrap_usize_u32(value: u32) -> usize {
    value as usize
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

/// Count `i32` widened to `f64` (exact for all `i32`
/// values, which stay below 2^53 in magnitude).
#[must_use]
pub const fn count_f64_i32(value: i32) -> f64 {
    value as f64
}
