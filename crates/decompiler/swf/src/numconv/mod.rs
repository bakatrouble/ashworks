// SPDX-License-Identifier: LGPL-3.0-or-later
//! Central numeric conversion helpers: the handful of
//! cast/comparison shapes the port needs, each with its
//! own conversion semantics stated once here instead of
//! per-call-site attributes.

pub mod byte_array_range;
pub mod byte_hex;
pub mod fix_item_counter_stack;
pub mod float;
pub mod java_double;
pub mod number_to_string;
pub mod utf8_codec;
pub mod wrap;

pub use float::*;
pub use wrap::*;

/// ECMAScript `Number::toString` for a double (radix 10):
/// Java `EcmaScript.toString(Object)` number arm
/// (EcmaScript.java:585-619) — the `(int)dn == dn`
/// shortcut first, then infinities/NaN, then
/// `EcmaNumberToString.stringFor` (faithful port in
/// the `number_to_string` submodule).
#[must_use]
pub fn number_to_string(value: f64) -> String {
    let dn = value;
    // Java `(int) dn` saturates (NaN -> 0); Rust `as i32`
    // saturates identically.
    let as_int = sat_i32(dn);
    if exact_eq(f64::from(as_int), dn) {
        return as_int.to_string();
    }
    if exact_eq(dn, f64::INFINITY) {
        return "Infinity".to_string();
    }
    if exact_eq(dn, f64::NEG_INFINITY) {
        return "-Infinity".to_string();
    }
    if dn.is_nan() {
        return "NaN".to_string();
    }
    number_to_string::string_for(dn)
}
