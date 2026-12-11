// SPDX-License-Identifier: LGPL-3.0-or-later
//! Narrowing conversions with a single documented justification each.
//!
//! This crate mirrors FFDec's Java-int arithmetic over single-SWF tables
//! (pool indices, script/method/class slots, bytecode offsets). Table sizes
//! are bounded by the input file (MBs), so `usize` values always fit `u32`;
//! branch offsets and bounds use Java `(int)` wraparound semantics, which
//! the `wrap`/`trunc` helpers below preserve bit-for-bit. Routing every
//! narrowing conversion through these helpers keeps the justification in
//! one place instead of scattered `allow`s.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "module-wide policy documented above; each helper names the conversion it performs"
)]

/// Table index or length (`usize`) to wire `u32`. Always fits: values come
/// from in-memory tables of one SWF, and ABC indices are u30 by format.
#[must_use]
pub fn to_u32(v: usize) -> u32 {
    v as u32
}

/// Bytecode offset (`usize`) to `i64` address math. Always fits: offsets
/// address one method body.
#[must_use]
pub fn to_i64(v: usize) -> i64 {
    v as i64
}

/// Reinterpret `u32` bits as `i32` (Java `(int)` cast wraparound parity for
/// branch offsets, bounds, and negativity guards).
#[must_use]
pub fn wrap_i32(v: u32) -> i32 {
    v as i32
}

/// Computed bytecode offset back to `u32`. Callers keep results in range;
/// wraparound matches Java-int parity on out-of-range garbage.
#[must_use]
pub fn trunc_u32(v: i64) -> u32 {
    v as u32
}

/// Masked byte value to `u8`. Callers pass values already masked to 8 bits.
#[must_use]
pub fn trunc_u8(v: u32) -> u8 {
    v as u8
}

/// Reinterpret `i32` bits as `u32` (low-bits masking, e.g. writeS24).
#[must_use]
pub fn bits_u32(v: i32) -> u32 {
    v as u32
}

/// Tag length to `u16`. Callers only use the short form when the length
/// fits (long form otherwise), so this always fits.
#[must_use]
pub fn to_u16(v: usize) -> u16 {
    v as u16
}
