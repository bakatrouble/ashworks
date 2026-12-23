//! Java-derived decimal128 representation and double-literal rules
//! (decimal-probe adaptation).
//!
//! Java references (`modules/asc/src/java/macromedia/asc/util/` and
//! `macromedia/abc/`, `macromedia/asc/embedding/avmplus/`):
//! - `Decimal128.toIEEE` emits the 16-byte big-endian IEEE-128 form
//!   (`IEEERep.getRep`, sign bit in byte 0, combo field choosing
//!   finite/Infinity/NaN/sNaN, biased exponent 6176)
//!   (`Decimal128.java:283-317,416-523`); `new Decimal128(byte[])`
//!   requires exactly 16 bytes (`Decimal128.java:548-551`) and pool
//!   index 0 is the implicit zero (`ConstantPool.java:247-252`,
//!   `AbcData.java:1148-1156` reads entries `1..size`).
//! - The emitter interns decimal constants by exact `ByteList`
//!   equality (`ActionBlockEmitter.java:376-397`).
//! - `PushNumber` (`ActionBlockEmitter.java:5809-5848`): integral
//!   doubles take the int ladder, everything else interns in the
//!   double pool; a `decimal`-typed value goes to `pushdecimal`.
//!
//! The Rust port has no `Decimal128` value type or arithmetic; the
//! decimal128 surface is the raw 16-byte pool section plus the
//! emitter's literal encode (`emitter/decimal128.rs`, slice 36),
//! asserted here against `Decimal128.toIEEE` byte patterns.

use ash_abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use ash_abc_core::op::{OP_PUSHBYTE, OP_PUSHDOUBLE, OP_PUSHINT, OP_PUSHSHORT};
use ash_abc_core::reader::{Error, Reader, Writer};
use ash_abc_core::structured::Abc;
use ash_abc_core::verify::{MethodBody, MethodInfo, VerifyError, verify_method};

use super::emitter_fixtures::emit_src;
use super::merge_support as sup;

/// One crafted IEEE-128 representation from its hex form (the exact
/// `Decimal128.toIEEE()` bytes for the labelled value).
fn rep(hex: &str) -> [u8; 16] {
    assert_eq!(hex.len(), 32, "rep hex: {hex}");
    let mut out = [0u8; 16];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex byte");
    }
    out
}

fn empty_pool(decimals: Option<Vec<[u8; 16]>>) -> ConstantPool {
    ConstantPool {
        ints: Vec::new(),
        uints: Vec::new(),
        doubles: Vec::new(),
        decimals,
        strings: Vec::new(),
        namespaces: Vec::new(),
        ns_sets: Vec::new(),
        multinames: Vec::new(),
    }
}

#[test]
fn crafted_ieee_reps_survive_pool_round_trip() {
    // Decimal128.toIEEE() byte patterns (reference output): ZERO,
    // NEGZERO (sign bit only), ONE, NaN (combo 0x1F), sNaN payload 7
    // (combo 0x1F + continuation bit), Infinity (combo 0x1E),
    // -Infinity, a 34-digit coefficient, and a 34-digit coefficient
    // whose leading digit 9 uses the combo>=0x18 form.
    let entries = [
        rep("22080000000000000000000000000000"), // ZERO
        rep("A2080000000000000000000000000000"), // NEGZERO
        rep("22080000000000000000000000000001"), // ONE
        rep("7C000000000000000000000000000000"), // NaN
        rep("7E000000000000000000000000000007"), // SNaN7
        rep("78000000000000000000000000000000"), // Infinity
        rep("F8000000000000000000000000000000"), // -Infinity
        rep("2608134B9C1E28E56F3C127177823534"), // 1234567890123456789012345678901234
        rep("6E080FF3FCFF3FCFF3FCFF3FCFF3FCFF"), // 9999999999999999999999999999999999
    ];
    let mut pool = empty_pool(Some(vec![[0u8; 16]]));
    pool.decimals.as_mut().expect("decimals").extend(entries);
    let mut w = Writer::new();
    pool.encode(&mut w);
    let bytes = w.into_bytes();
    let mut r = Reader::new(&bytes);
    let back = ConstantPool::decode(&mut r, true).expect("decode");
    assert_eq!(back, pool, "crafted reps must round-trip byte-exactly");
    assert_eq!(r.remaining(), 0, "pool decode must consume the section");
    // Re-encoding the decoded pool is byte-identical.
    let mut w = Writer::new();
    back.encode(&mut w);
    assert_eq!(w.into_bytes(), bytes, "re-encode must be identical");
}

#[test]
fn decimal_pool_count_conventions() {
    // Java reads the count, then entries 1..count (AbcData.java:
    // 1148-1156): count 0 = no section entries, count 1 = dummy
    // only (no payload bytes on the wire for index 0).
    for decimals in [Some(Vec::new()), Some(vec![[0u8; 16]])] {
        let pool = empty_pool(decimals.clone());
        let mut w = Writer::new();
        pool.encode(&mut w);
        let bytes = w.into_bytes();
        let mut r = Reader::new(&bytes);
        let back = ConstantPool::decode(&mut r, true).expect("decode");
        assert_eq!(back.decimals, decimals, "count convention round-trip");
        assert_eq!(r.remaining(), 0);
    }
}

#[test]
fn truncated_decimal_entry_is_decode_error() {
    // Java: `new Decimal128(rep)` throws unless rep is exactly 16
    // bytes (Decimal128.java:550-551); the pool reader surfaces a
    // short entry as an EOF error needing the full 16 bytes.
    let mut bytes = vec![0u8, 0, 0, 2]; // ints/uints/doubles 0, decimals 2
    bytes.extend_from_slice(&[0xAA; 8]); // only half of entry 1
    let mut r = Reader::new(&bytes);
    assert!(
        matches!(
            ConstantPool::decode(&mut r, true),
            Err(Error::UnexpectedEof { need: 16, .. })
        ),
        "short decimal entry must error needing 16 bytes"
    );
}

#[test]
fn verify_pushdecimal_bounds_decimal_pool() {
    // pushdecimal indexes the decimal pool like the other numeric
    // pools: index 1 is the first real entry; past-the-end and a
    // missing section (minor < 17 pools decode as None) are errors
    // naming the decimal pool and its length.
    let mut pool = empty_pool(Some(vec![[0u8; 16], [1u8; 16]]));
    pool.strings = vec![Vec::new(), b"void".to_vec()];
    pool.namespaces = vec![(0, 0), (C_PACKAGE_NS, 0)];
    pool.multinames = vec![
        Multiname::QName { ns: 0, name: 0 },
        Multiname::QName { ns: 1, name: 1 },
    ];
    let method = MethodInfo {
        return_type: 1,
        param_count: 0,
    };
    let body = |code: Vec<u8>| MethodBody {
        method: 0,
        max_stack: 4,
        max_registers: 2,
        scope_depth: 0,
        max_scope: 0,
        code,
        exceptions: Vec::new(),
    };
    let push = |index: u8| vec![0x33, index, 0x29, 0x47]; // pushdecimal i; pop; returnvoid
    assert!(
        verify_method(&pool, &method, &body(push(1)), 4, 2).is_ok(),
        "pushdecimal 1 in bounds"
    );
    match verify_method(&pool, &method, &body(push(2)), 4, 2) {
        Err(VerifyError::PoolIndexOutOfBounds {
            kind,
            index,
            pool_len,
            ..
        }) => {
            assert_eq!(kind, "decimal");
            assert_eq!(index, 2);
            assert_eq!(pool_len, 2, "dummy + one entry");
        }
        other => panic!("pushdecimal 2 must be out of bounds, got {other:?}"),
    }
    pool.decimals = None;
    match verify_method(&pool, &method, &body(push(1)), 4, 2) {
        Err(VerifyError::PoolIndexOutOfBounds {
            kind,
            index,
            pool_len,
            ..
        }) => {
            assert_eq!(kind, "decimal");
            assert_eq!(index, 1);
            assert_eq!(pool_len, 0, "absent section has length 0");
        }
        other => panic!("pushdecimal 1 without section must err, got {other:?}"),
    }
}

#[test]
fn merge_dedups_decimals_by_exact_bytes() {
    // addDecimalConstant dedups by ByteList equality: NEGZERO and
    // ZERO reps differ only in the sign bit (byte 0xA2 vs 0x22) and
    // stay distinct; the same NEGZERO rep in both files interns once.
    let negzero = rep("A2080000000000000000000000000000");
    let zero = rep("22080000000000000000000000000000");
    let pool_dec = |decimals: &[[u8; 16]]| {
        let mut p = sup::pool(&[], &[], &[], vec![], &[]);
        p.decimals = Some({
            let mut v = vec![[0u8; 16]];
            v.extend_from_slice(decimals);
            v
        });
        p
    };
    // A: pushdecimal 1 (NEGZERO). B: pushdecimal 1 (ZERO), 2 (NEGZERO).
    let abc_a = sup::assemble_minor(
        17,
        &pool_dec(&[negzero]),
        &[],
        &[],
        &[(0, vec![])],
        &[(0, vec![0x33, 0x01, 0x29, 0x47])],
    );
    let abc_b = sup::assemble_minor(
        17,
        &pool_dec(&[zero, negzero]),
        &[],
        &[],
        &[(0, vec![])],
        &[(0, vec![0x33, 0x01, 0x29, 0x47, 0x33, 0x02, 0x29, 0x47])],
    );
    let merged =
        ash_abc_core::merge_abcs(&[&abc_a, &abc_b], &ash_abc_core::MergeOptions::default())
            .expect("merge");
    let file = ash_abc_core::UnifiedAbc::round_trip(&merged).expect("round trip");
    assert_eq!(
        file.pool.decimals,
        Some(vec![[0u8; 16], negzero, zero]),
        "first-insert order, exact-bytes dedup (ZERO != NEGZERO)"
    );
    let structured = ash_abc_core::structured::decode_abc(&merged).expect("decode");
    let codes: Vec<&Vec<u8>> = structured.bodies.iter().map(|b| &b.code).collect();
    assert_eq!(codes.len(), 2, "one body per input: {codes:?}");
    assert_eq!(codes[0].as_slice(), &[0x33, 0x01, 0x29, 0x47], "A keeps 1");
    assert_eq!(
        codes[1].as_slice(),
        &[0x33, 0x02, 0x29, 0x47, 0x33, 0x01, 0x29, 0x47],
        "B remaps ZERO->2, NEGZERO->1"
    );
}

/// Emit `return <literal>;` and decode the structured ABC.
fn return_abc(literal: &str) -> Abc {
    let src = format!(
        "package {{ public class N {{ public function f():Number {{ return {literal}; }} }} }}"
    );
    let (bytes, _) = emit_src(&src);
    ash_abc_core::structured::decode_abc(&bytes).expect("structured decode")
}

/// Whether any body contains the exact byte window.
fn any_body_has(abc: &Abc, window: &[u8]) -> bool {
    abc.bodies
        .iter()
        .any(|b| b.code.windows(window.len()).any(|w| w == window))
}

#[test]
fn integral_float_literals_take_int_ladder() {
    // PushNumber TYPE_double: `dval == val.intValue()` (with
    // intValue() == (int)dval) routes integral doubles to the int
    // ladder: pushbyte in [-128,128), pushshort in the i16 range,
    // else an int-pool pushint — no double pool entry.
    let abc = return_abc("5.0");
    assert!(any_body_has(&abc, &[OP_PUSHBYTE, 5]), "5.0 -> pushbyte 5");
    assert!(
        abc.pool.doubles.is_empty(),
        "no double interned: {:?}",
        abc.pool.doubles
    );
    assert!(abc.pool.ints.is_empty(), "pushbyte needs no int pool");

    let abc = return_abc("2e3");
    assert!(
        any_body_has(&abc, &[OP_PUSHSHORT, 0xD0, 0x0F]),
        "2e3 -> pushshort 2000 (u30 d0 0f)"
    );
    assert!(abc.pool.doubles.is_empty(), "no double interned for 2e3");

    let abc = return_abc("100000.0");
    assert!(
        abc.pool.ints.contains(&100_000),
        "ints: {:?}",
        abc.pool.ints
    );
    assert!(
        any_body_has(&abc, &[OP_PUSHINT, 1]),
        "100000.0 -> pushint 1"
    );
    assert!(
        abc.pool.doubles.is_empty(),
        "no double interned for 100000.0"
    );
}

#[test]
fn nonintegral_and_saturating_float_literals_pushdouble() {
    // The PushNumber double branch's else arm: fractions, ±0.0
    // (both zeros fail the `dval != -0` guard — Java +0.0 == -0.0 —
    // so neither takes the int ladder), and integral magnitudes
    // whose (int) cast saturates (2147483648.0, 4_294_967_295.0) all
    // land in the double pool with exact bits.
    for (literal, expected) in [
        ("1.5", 1.5f64),
        ("0.0", 0.0),
        ("2147483648.0", 2_147_483_648.0),
        ("4294967295.0", 4_294_967_295.0),
    ] {
        let abc = return_abc(literal);
        assert!(
            any_body_has(&abc, &[OP_PUSHDOUBLE, 1]),
            "{literal} -> pushdouble 1"
        );
        assert_eq!(
            abc.pool.doubles,
            vec![0u64, expected.to_bits()],
            "{literal} double bits"
        );
        assert!(abc.pool.ints.is_empty(), "{literal} must not intern ints");
    }
    // -0.0 keeps its sign bit in the pool (Java DoubleNumberConstant
    // stores the raw double; the int ladder explicitly excludes it).
    let abc = return_abc("-0.0");
    assert_eq!(
        abc.pool.doubles,
        vec![0u64, (-0.0f64).to_bits()],
        "-0.0 bits: {:x?}",
        abc.pool.doubles
    );
    assert!(
        any_body_has(&abc, &[OP_PUSHDOUBLE, 1]),
        "-0.0 -> pushdouble 1"
    );
}

#[test]
fn long_integer_literal_falls_back_to_pushdouble() {
    // getDoubleValueOrInt treats digit strings longer than 10
    // chars as doubles (ActionBlockEmitter.java:1556-1560):
    // Double.valueOf of the 34-digit text, which PushNumber then
    // pushes as a double (its (int) truncation saturates, so the
    // int-ladder equality fails).  The Rust emitter reaches the
    // same f64 by parsing after the i32/u32 attempts fail.
    let text = "1234567890123456789012345678901234";
    let abc = return_abc(text);
    let expected: f64 = text.parse().expect("f64 parse");
    assert_eq!(
        abc.pool.doubles,
        vec![0u64, expected.to_bits()],
        "34-digit literal double bits"
    );
    assert!(abc.pool.ints.is_empty() && abc.pool.uints.is_empty());
    assert!(
        any_body_has(&abc, &[OP_PUSHDOUBLE, 1]),
        "34-digit literal -> pushdouble 1"
    );
}

/// Emit without the Ruffle assertion (no decimal-pool support there).
fn emit_decimal_src(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let (bytes, _) = ash_abc_emit::emit_program(&prog).expect("fixture must emit");
    ash_abc_core::UnifiedAbc::round_trip(&bytes).expect("UnifiedAbc must round-trip emitted ABC");
    bytes
}

#[test]
fn decimal_suffix_literal_emits_pushdecimal_and_minor17() {
    // Slice 36: `1.5m` interns its exact IEEE rep, pushdecimal, minor 17.
    let bytes = emit_decimal_src(
        "package { public class N { public function f():Number { return 1.5m; } } }",
    );
    assert_eq!(u16::from_le_bytes([bytes[0], bytes[1]]), 17, "minor");
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    assert_eq!(
        abc.pool.decimals,
        Some(vec![[0u8; 16], rep("2207c000000000000000000000000015")]),
        "decimal pool entries"
    );
    assert!(any_body_has(&abc, &[0x33, 1]), "1.5m -> pushdecimal 1");
    // Negated literal folds the sign bit (-2.5 rep).
    let neg_src = "package { public class N { public function f():Number { return -2.5m; } } }";
    let neg_bytes = emit_decimal_src(neg_src);
    let abc = ash_abc_core::structured::decode_abc(&neg_bytes).expect("structured decode");
    assert_eq!(
        abc.pool.decimals,
        Some(vec![[0u8; 16], rep("a207c000000000000000000000000025")]),
        "negated decimal rep"
    );
}

#[test]
fn double_suffix_literal_stays_double_and_minor16() {
    // `d` forces double (ActionBlockEmitter.java:1747-1753).
    let (bytes, _) =
        emit_src("package { public class N { public function f():Number { return 1.5d; } } }");
    assert_eq!(u16::from_le_bytes([bytes[0], bytes[1]]), 16, "minor");
    let abc = ash_abc_core::structured::decode_abc(&bytes).expect("structured decode");
    assert_eq!(abc.pool.decimals, None, "no decimal section");
    assert!(
        any_body_has(&abc, &[OP_PUSHDOUBLE, 1]),
        "1.5d -> pushdouble 1"
    );
}
