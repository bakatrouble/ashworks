// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-229 slice 2a: faithful `EcmaNumberToString`
//! port (EcmaNumberToString.java) behind
//! `EcmaScript.toString` semantics. Expected values are
//! the ECMA-262 Number::toString results FFDec's
//! algorithm produces (exponent form at >= 1e21 and
//! < 1e-6, signed two-digit-minimum exponent).

use ffdec_lib::flash::ecma::{number_to_string, number_to_string::string_for};

#[test]
#[allow(
    clippy::unreadable_literal,
    reason = "test literals mirror the Java corpus values verbatim"
)]
fn ecma_number_to_string_plain_and_fraction() {
    assert_eq!(number_to_string(0.0), "0");
    assert_eq!(number_to_string(-0.0), "0");
    assert_eq!(number_to_string(1.0), "1");
    assert_eq!(number_to_string(5.0), "5");
    assert_eq!(number_to_string(100.0), "100");
    assert_eq!(number_to_string(12300.0), "12300");
    assert_eq!(number_to_string(1.5), "1.5");
    assert_eq!(number_to_string(-1.5), "-1.5");
    assert_eq!(number_to_string(0.5), "0.5");
    assert_eq!(number_to_string(0.1), "0.1");
    assert_eq!(number_to_string(1.0 / 3.0), "0.3333333333333333");
    assert_eq!(number_to_string(123.456), "123.456");
    assert_eq!(number_to_string(1234567.89), "1234567.89");
    assert_eq!(number_to_string(0.000123), "0.000123");
}

#[test]
#[allow(
    clippy::unreadable_literal,
    reason = "test literals mirror the Java corpus values verbatim"
)]
fn ecma_number_to_string_exponent_thresholds() {
    // 1e-6 stays plain, below it exponent form.
    assert_eq!(number_to_string(1e-6), "0.000001");
    assert_eq!(number_to_string(1e-7), "1e-7");
    assert_eq!(number_to_string(2.5e-10), "2.5e-10");
    // 1e20 stays plain (21 digits), 1e21 switches.
    assert_eq!(number_to_string(1e20), "100000000000000000000");
    assert_eq!(number_to_string(1e21), "1e+21");
    assert_eq!(number_to_string(1e100), "1e+100");
    assert_eq!(
        number_to_string(1.234_567_890_123_456_8e20),
        "123456789012345680000"
    );
    // Extreme values through the BigInteger hard path. The
    // FFDec algorithm renders the min subnormal as
    // "4.9e-324" (verified against the Java class itself),
    // not the ECMA-shortest "5e-324".
    assert_eq!(number_to_string(5e-324), "4.9e-324");
    assert_eq!(
        number_to_string(1.797_693_134_862_315_7e308),
        "1.7976931348623157e+308"
    );
    assert_eq!(
        number_to_string(2.225_073_858_507_201_4e-308),
        "2.2250738585072014e-308"
    );
}

#[test]
#[allow(
    clippy::unreadable_literal,
    reason = "test literals mirror the Java corpus values verbatim"
)]
fn ecma_number_to_string_specials_and_raw_string_for() {
    assert_eq!(number_to_string(f64::NAN), "NaN");
    assert_eq!(number_to_string(f64::INFINITY), "Infinity");
    assert_eq!(number_to_string(f64::NEG_INFINITY), "-Infinity");
    // Raw EcmaNumberToString.stringFor (no int shortcut):
    // zero renders through the <= 0 exponent branch.
    assert_eq!(string_for(0.0), "0.0");
    assert_eq!(string_for(f64::INFINITY), "Infinity");
    assert_eq!(string_for(f64::NEG_INFINITY), "-Infinity");
    assert_eq!(string_for(f64::NAN), "NaN");
    assert_eq!(string_for(1e21), "1e+21");
}

/// Cross-checked against the Java class itself: 3896
/// cases (2000 seeded-random bit patterns + powers of
/// ten and their nextup/nextdown neighbors, generated
/// with `java.util.Random(2750)`) matched exactly during
/// the FLEX-229 port; a representative subset is pinned
/// here (bits, Java `stringFor` output).
#[test]
#[allow(
    clippy::unreadable_literal,
    reason = "test literals mirror the Java corpus values verbatim"
)]
fn ecma_number_to_string_java_corpus_subset() {
    let cases: &[(u64, &str)] = &[
        (0xe0b1142a281b6fbb, "-5.862114419360038e+157"),
        (0xd52576b71180ab9, "1.6788735283932036e-244"),
        (0x2f201d49fa, "9.99999999994e-313"),
        (0x1a56e1fc2f8f35a, "1.0000000000000002e-300"),
        (0x4585d003f6488af, "1e-287"),
        (0x6d62884f31e93fe, "9.999999999999998e-276"),
        (0x954272053ed4475, "1.0000000000000002e-263"),
        (0xc06e93f5da2824c, "1e-250"),
        (0xe84d6695b193bf7, "9.999999999999998e-239"),
        (0x1102f39e794d9d8c, "1.0000000000000001e-226"),
        (0x13b58ba6fab6f36c, "1e-213"),
        (0x16339874ddd8c622, "9.999999999999998e-202"),
        (0x18b1d270cc510560, "1.0000000000000003e-189"),
        (0x1b6442e4fb671960, "1e-176"),
        (0x1de26d73f9d764b8, "9.999999999999998e-165"),
        (0x2060c27fa028b0f0, "1.0000000000000003e-152"),
        (0x23130dbb6b8d674f, "1e-139"),
        (0x2591544581b7dec1, "9.999999999999998e-128"),
        (0x280f8587e7083e31, "1.0000000000000002e-115"),
        (0x2ac1eaff4a98553d, "1e-102"),
        (0x2d404bd984990e6e, "9.999999999999998e-91"),
        (0x2fbda48ce468e7c8, "1.0000000000000001e-78"),
        (0x3270d9976a5d5297, "1e-65"),
        (0x34eea6608e29b24c, "9.999999999999999e-54"),
        (0x376be03d0bf225c8, "1.0000000000000001e-41"),
        (0x3a1fb0f6be506019, "1e-28"),
        (0x3c9cd2b297d889bb, "9.999999999999999e-17"),
        (0x3f1a36e2eb1c432e, "0.00010000000000000002"),
        (0x41cdcd6500000000, "1000000000"),
        (0x444b1ae4d6e2ef4f, "999999999999999900000"),
        (0x46c8a6e32246c99d, "1.0000000000000001e+33"),
        (0x497c06a5ec5433c6, "1.0e+46"),
        (0x4bf97d4df19d6056, "9.999999999999998e+57"),
        (0x4e772ebad6ddc73e, "1.0000000000000002e+70"),
        (0x512a5b01b605557b, "1e+83"),
        (0x53a7f85de8ad5c4e, "9.999999999999999e+94"),
        (0x5625ccfe3d35d80f, "1.0000000000000001e+107"),
        (0x58d8c8dac6a0342a, "1.0e+120"),
        (0x5b568a9c942f3ba2, "9.999999999999998e+131"),
        (0x5dd4805738b51a76, "1.0000000000000002e+144"),
        (0x60874eac2e8727b1, "1.0e+157"),
        (0x630532a837eae8a4, "9.999999999999998e+168"),
        (0x6583478410f4c7ed, "1.0000000000000001e+181"),
        (0x6835eb082cca94d7, "1.0e+194"),
        (0x6ab3ef342d37a407, "9.999999999999999e+205"),
        (0x6d3221563a9b7324, "1.0000000000000003e+218"),
        (0x6fe49c96cd6d16cc, "1e+231"),
        (0x7262bf07a143f6d3, "9.999999999999999e+242"),
        (0x74e10cb132c2ff64, "1.0000000000000002e+255"),
        (0x779362149cbd3226, "1.0e+268"),
        (0x7a11a0fc668aac6f, "9.999999999999998e+279"),
        (0x7c9008896bcf54fb, "1.0000000000000002e+292"),
        (0x7f423a516e82d9ba, "1.0e+305"),
    ];
    for (bits, expected) in cases {
        assert_eq!(
            string_for(f64::from_bits(*bits)),
            *expected,
            "bits {bits:#x}"
        );
    }
}
