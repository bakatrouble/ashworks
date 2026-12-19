// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-229 slice 3a: Decimal128 IEEE decode subset
//! (macromedia.asc.util.Decimal128). Byte vectors and
//! expected renderings generated with the Java class
//! (`new Decimal128(string).toIEEE(ctx)` round-trip +
//! manual special patterns); toString/toActionScriptString
//! compared exactly.

use ffdec_lib::flash::abc::types::decimal128::Decimal128;

#[expect(clippy::expect_used, reason = "test fixture hex is well-formed")]
fn from_hex(hex: &str) -> Decimal128 {
    let mut rep = [0u8; 16];
    for (i, byte) in rep.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).expect("hex byte");
    }
    Decimal128::from_ieee_bytes(&rep)
}

#[test]
fn decimal128_round_trip_renderings() {
    // (ieee hex, Java toString, Java toActionScriptString)
    let cases: &[(&str, &str, &str)] = &[
        ("22080000000000000000000000000000", "0", "0m"),
        ("22080000000000000000000000000001", "1", "1m"),
        ("a2080000000000000000000000000001", "-1", "-1m"),
        ("22074000000000000000000000028e56", "123.456", "123.456m"),
        ("2208c000000000000000000000000001", "1E+3", "1000m"),
        ("22074000000000000000000000000001", "0.001", "0.001m"),
        ("22064000000000000000000000000001", "1E-7", "0.0000001m"),
        (
            "21ff8000000000000000000000000001",
            "1E-34",
            "0.0000000000000000000000000000000001m",
        ),
        (
            "2608134b9c1e28e56f3c127177823534",
            "1234567890123456789012345678901234",
            "1234567890123456789012345678901234m",
        ),
        ("220780000000000000000000000000ff", "9.99", "9.99m"),
        ("a207c000000000000000000000000005", "-0.5", "-0.5m"),
        (
            "260ac000000000000000000000000000",
            "1.000000000000000000000000000000000E+44",
            "100000000000000000000000000000000000000000000m",
        ),
        (
            "22054000000000000000000000000015",
            "1.5E-10",
            "0.00000000015m",
        ),
        (
            "2205c000000000000000000000000534",
            "0.000001234",
            "0.000001234m",
        ),
        ("2207c000000000000000000000000015", "1.5", "1.5m"),
    ];
    for (hex, expected_to_string, expected_as) in cases {
        let decimal = from_hex(hex);
        assert_eq!(decimal.to_string(), *expected_to_string, "toString {hex}");
        assert_eq!(
            decimal.to_action_script_string(),
            *expected_as,
            "toActionScriptString {hex}"
        );
        assert!(decimal.is_finite());
    }
}

#[test]
fn decimal128_specials() {
    let pos_inf = from_hex("78000000000000000000000000000000");
    assert_eq!(pos_inf.to_string(), "Infinity");
    assert_eq!(pos_inf.to_action_script_string(), "Infinity");
    assert!(!pos_inf.is_finite());
    assert_eq!(pos_inf.double_value(), f64::INFINITY);

    let neg_inf = from_hex("f8000000000000000000000000000000");
    assert_eq!(neg_inf.to_string(), "-Infinity");
    assert_eq!(neg_inf.double_value(), f64::NEG_INFINITY);

    let qnan = from_hex("7c000000000000000000000000000000");
    assert_eq!(qnan.to_string(), "NaN");
    assert_eq!(qnan.to_action_script_string(), "NaN");
    assert!(qnan.is_nan() && !qnan.is_s_nan());
    assert!(qnan.double_value().is_nan());

    let snan_payload = from_hex("7e00000000000000000000000000002a");
    assert_eq!(snan_payload.to_string(), "SNaN82");
    assert_eq!(snan_payload.to_action_script_string(), "NaN");
    assert!(snan_payload.is_s_nan());
}

#[test]
fn decimal128_double_values() {
    assert_eq!(
        from_hex("22074000000000000000000000028e56").double_value(),
        123.456
    );
    assert_eq!(
        from_hex("a207c000000000000000000000000005").double_value(),
        -0.5
    );
    assert_eq!(
        from_hex("2608134b9c1e28e56f3c127177823534").double_value(),
        1.234_567_890_123_456_8e33
    );
}
