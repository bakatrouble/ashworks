// SPDX-License-Identifier: LGPL-3.0-or-later
//! Byte-to-hex formatting (Java `Helper.byteToHex`,
//! `Helper.java:681-683`): numeric leaf helper.

/// Lowercase two-digit hex form (Java
/// `Helper.byteToHex`, `Helper.java:681-683`:
/// cached `String.format("%02x", b & 0xff)`).
#[must_use]
pub fn byte_to_hex(byte: u8) -> String {
    format!("{byte:02x}")
}
