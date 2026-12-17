// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.ecma` (9 Java files; see file
//! map). Slice 1 provides only ECMAScript number-to-string
//! (`EcmaNumberToString`), which `EcmaValue` needs; the remaining
//! primitive/object/array classes land with the graph simplification
//! slice that consumes them.

/// ECMAScript `Number::toString` for a double (radix 10).
///
/// Port of the algorithm in FFDec's `EcmaScript.toString(double)`
/// (used via `EcmaNumberToString`): integral values print without a
/// fraction, others use the shortest round-trip decimal (Rust's
/// `{}` formatting for `f64` matches Java `Double.toString` on the
/// values that reach this path; exponent form differs and is
/// normalized in the ecma slice).
#[must_use]
pub fn number_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let s = format!("{value}");
    s
}
