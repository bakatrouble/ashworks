// SPDX-License-Identifier: LGPL-3.0-or-later
//! Wrapping integer narrowing/reinterpretation
//! helpers of [`super`]: Java `(int)`/`(byte)` cast
//! semantics stated once per source/target pair.

/// Wrapping narrowing of an `i64` bit pattern to `i32`
/// (low 32 bits, Java `(int)` cast semantics).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low 32 bits (target-width int cast semantics)"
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

/// Widening `usize` to `u64` bit pattern.
#[must_use]
pub const fn wrap_u64_usize(value: usize) -> u64 {
    value as u64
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

/// Wrapping narrowing of a `u32` bit pattern to
/// `u8` (low byte).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low byte of the value"
)]
pub const fn wrap_u8_u32(value: u32) -> u8 {
    value as u8
}

/// Wrapping narrowing of an `i32` bit pattern to
/// `u8` (low byte).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "wrapping narrowing keeps the low byte of the value"
)]
pub const fn wrap_u8_i32(value: i32) -> u8 {
    value as u8
}

/// Wrapping narrowing of a `usize` bit pattern to
/// `u8` (low byte).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low byte of the count value"
)]
pub const fn wrap_u8_usize(value: usize) -> u8 {
    value as u8
}

/// Wrapping narrowing of a `u32` bit pattern to
/// `u16` (low 16 bits).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low 16 bits of the value"
)]
pub const fn wrap_u16_u32(value: u32) -> u16 {
    value as u16
}

/// Wrapping narrowing of an `i32` bit pattern to
/// `u16` (low 16 bits).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "wrapping narrowing keeps the low 16 bits of the value"
)]
pub const fn wrap_u16_i32(value: i32) -> u16 {
    value as u16
}

/// Reinterpretation of a `u8` bit pattern as `i8`
/// (sign bit is data).
#[must_use]
pub const fn wrap_i8_u8(value: u8) -> i8 {
    value.cast_signed()
}

/// Wrapping narrowing of an `i32` bit pattern to
/// `i8` (low byte, sign-extended by the target type).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low byte of the operand"
)]
pub const fn wrap_i8_i32(value: i32) -> i8 {
    value as i8
}

/// Wrapping narrowing of an `i64` bit pattern to
/// `i8` (low byte).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low byte of the operand"
)]
pub const fn wrap_i8_i64(value: i64) -> i8 {
    value as i8
}

/// Reinterpretation of a `u16` bit pattern as `i16`
/// (sign bit is data).
#[must_use]
pub const fn wrap_i16_u16(value: u16) -> i16 {
    value.cast_signed()
}

/// Wrapping narrowing of an `i32` bit pattern to
/// `i16` (low 16 bits).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low 16 bits of the operand"
)]
pub const fn wrap_i16_i32(value: i32) -> i16 {
    value as i16
}

/// Wrapping narrowing of an `i64` bit pattern to
/// `i16` (low 16 bits).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low 16 bits of the operand"
)]
pub const fn wrap_i16_i64(value: i64) -> i16 {
    value as i16
}

/// Widening `i32` to `u64` bit pattern.
#[must_use]
#[expect(
    clippy::cast_sign_loss,
    reason = "bit pattern is reinterpreted unsigned widened value"
)]
pub const fn wrap_u64_i32(value: i32) -> u64 {
    value as u64
}

/// Wrapping narrowing of an `i64` bit pattern to
/// `u8` (low byte).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "wrapping narrowing keeps the low byte of the value"
)]
pub const fn wrap_u8_i64(value: i64) -> u8 {
    value as u8
}

/// Wrapping narrowing of a `u16` bit pattern to
/// `u8` (low byte).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "wrapping narrowing keeps the low byte of the pixel component"
)]
pub const fn wrap_u8_u16(value: u16) -> u8 {
    value as u8
}
