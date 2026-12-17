//! Structured ABC model: decode/encode model preservation over
//! emitted bodies, swf conversion content round-trips, malformed
//! input. Byte identity of our own codec output is not pinned;
//! decode-back content equality is.

use super::emitter_helpers::{emit_src, ruffle_abc};
use abc::constant_pool::ConstantPool;
use abc::structured::{Abc, Script, Trait, decode_abc, encode_abc};

const FLOW_SRC: &str = r#"package {
    public class Flow {
        public function run(n:int):int {
            var total:int = 0;
            for (var i:int = 0; i < n; i += 1) {
                if (i == 2) { continue; }
                switch (i) {
                    case 0: total += 1; break;
                    default: total += i; break;
                }
            }
            try { throw new Error("boom"); } catch (e:Error) { total += 10; }
            return total;
        }
        public function maybe(s:String = "hi", n:int = 42):String { return s; }
    }
}"#;

/// Content survival across a swf conversion: method/script/body
/// inventory, per-body bytecode and exception counts, and pool
/// string contents (as a multiset; pool order is not contractual).
fn assert_content_preserved(want: &Abc, got: &Abc) {
    assert_eq!(got.major, want.major);
    assert_eq!(got.methods.len(), want.methods.len());
    assert_eq!(got.scripts.len(), want.scripts.len());
    assert_eq!(got.bodies.len(), want.bodies.len());
    for (before, after) in want.bodies.iter().zip(&got.bodies) {
        assert_eq!(after.code, before.code, "body bytecode survives conversion");
        assert_eq!(after.exceptions.len(), before.exceptions.len());
    }
    let mut want_strings: Vec<&[u8]> = want.pool.strings.iter().map(Vec::as_slice).collect();
    let mut got_strings: Vec<&[u8]> = got.pool.strings.iter().map(Vec::as_slice).collect();
    want_strings.sort_unstable();
    got_strings.sort_unstable();
    assert_eq!(got_strings, want_strings, "pool string contents survive");
}

#[test]
fn emitted_decode_encode_preserves_model() {
    let (bytes, _stats) = emit_src(FLOW_SRC);
    let decoded = decode_abc(&bytes).expect("decode emitted ABC");
    assert_eq!(decoded.major, 46);
    assert!(!decoded.methods.is_empty());
    assert!(!decoded.bodies.is_empty());
    assert!(!decoded.scripts.is_empty());
    // Decode-back equality: re-encoding then re-decoding yields the
    // same structured model. A changed pool entry, method, or body
    // anywhere in the model fails this; encoding details do not.
    let re_encoded = encode_abc(&decoded).expect("encode structured model");
    let back = decode_abc(&re_encoded).expect("decode re-encoded ABC");
    assert_eq!(back, decoded);
}

#[test]
fn emitted_swf_conversion_round_trip_preserves_content() {
    let (bytes, _stats) = emit_src(FLOW_SRC);
    // structured -> swf -> structured
    let decoded = decode_abc(&bytes).expect("decode");
    let swf_abc = decoded.to_swf_abc().expect("to swf");
    let back = Abc::from_swf_abc(&swf_abc).expect("from swf");
    assert_content_preserved(&decoded, &back);
    // swf (via the ruffle reader) -> structured
    let ruffle = ruffle_abc(&bytes);
    let from_ruffle = Abc::from_swf_abc(&ruffle).expect("from ruffle abc");
    assert_content_preserved(&decoded, &from_ruffle);
}

#[test]
fn synthetic_method_bodies_survive_codec() {
    // The structured codec copies each method body's bytecode
    // unchanged: decoded body code and exception ranges survive a
    // decode → encode → decode cycle untouched.
    let (bytes, _stats) = emit_src(FLOW_SRC);
    let decoded = decode_abc(&bytes).expect("decode synthetic ABC");
    assert!(
        !decoded.bodies.is_empty(),
        "synthetic class has method bodies"
    );
    let re_encoded = encode_abc(&decoded).expect("encode");
    let back = decode_abc(&re_encoded).expect("decode re-encoded ABC");
    assert_eq!(back.major, decoded.major);
    assert_eq!(back.bodies.len(), decoded.bodies.len());
    for (before, after) in decoded.bodies.iter().zip(&back.bodies) {
        assert_eq!(after.code, before.code, "body bytecode survives the codec");
        assert_eq!(after.exceptions.len(), before.exceptions.len());
        for (b_exc, a_exc) in before.exceptions.iter().zip(&after.exceptions) {
            assert_eq!(
                (a_exc.from_offset, a_exc.to_offset, a_exc.target_offset),
                (b_exc.from_offset, b_exc.to_offset, b_exc.target_offset),
                "exception range survives the codec"
            );
        }
    }
}

#[test]
fn malformed_inputs_are_errors_not_panics() {
    for data in [&[][..], &[0x10, 0x00], &[0xff; 64]] {
        assert!(
            decode_abc(data).is_err(),
            "malformed input must err: {} bytes",
            data.len()
        );
    }
    let (bytes, _stats) = emit_src(FLOW_SRC);
    let half = &bytes[..bytes.len() / 2];
    assert!(decode_abc(half).is_err(), "truncated ABC must err");
    let mut trailing = bytes.clone();
    trailing.extend_from_slice(&[0x00, 0x01]);
    assert!(decode_abc(&trailing).is_err(), "trailing bytes must err");
}

fn empty_pool() -> ConstantPool {
    ConstantPool {
        ints: vec![],
        uints: vec![],
        doubles: vec![],
        decimals: None,
        strings: vec![],
        namespaces: vec![],
        ns_sets: vec![],
        multinames: vec![],
    }
}

#[test]
fn encode_rejects_bad_trait_tag() {
    let abc = Abc {
        minor: 16,
        major: 46,
        pool: empty_pool(),
        floats: vec![],
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![Trait {
                name: 0,
                kind: 0x09,
                slot_or_disp: 0,
                type_or_target: 0,
                value: 0,
                value_kind: 0,
                metadata: None,
            }],
        }],
        bodies: vec![],
    };
    let err = encode_abc(&abc).expect_err("bad trait tag must err");
    assert!(err.to_string().contains("bad trait tag"), "err: {err}");
}

#[test]
fn decimal_pool_cannot_convert_to_swf() {
    let mut abc = Abc {
        minor: 17,
        major: 46,
        pool: empty_pool(),
        floats: vec![],
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    };
    abc.pool.decimals = Some(vec![[0; 16], [1; 16]]);
    let err = abc.to_swf_abc().expect_err("decimal pool must not convert");
    assert!(err.to_string().contains("decimal"), "err: {err}");
}

#[test]
fn float_pool_round_trips_at_gated_version() {
    // FFDec `ABC.java:920` hasFloatSupport: version >= (47,16)
    // carries a float pool section (after decimals, before
    // strings); structured decode/encode preserve it.
    let floats = vec![0u32, 1.5f32.to_bits(), (-0.25f32).to_bits()];
    let abc = Abc {
        minor: 16,
        major: 47,
        pool: empty_pool(),
        floats: floats.clone(),
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    };
    let bytes = encode_abc(&abc).expect("float ABC must encode");
    let back = decode_abc(&bytes).expect("float ABC must decode");
    assert_eq!(back.floats, floats);
    let bytes2 = encode_abc(&back).expect("re-encode must succeed");
    assert_eq!(bytes2, bytes, "float section re-encodes byte-identically");
}
