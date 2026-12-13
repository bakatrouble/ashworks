//! Structured ABC model: decode/encode byte identity over emitted
//! bodies, swf conversion round-trips, malformed input.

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

/// Byte-equality with a first-difference report (offsets + windows).
fn assert_bytes_eq(got: &[u8], want: &[u8]) {
    if got == want {
        return;
    }
    let at = got
        .iter()
        .zip(want.iter())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| got.len().min(want.len()));
    let lo = at.saturating_sub(16);
    panic!(
        "bytes differ at offset {at} (got {} bytes, want {} bytes)\n got[{}..]: {:02x?}\nwant[{}..]: {:02x?}",
        got.len(),
        want.len(),
        lo,
        &got[lo..(at + 24).min(got.len())],
        lo,
        &want[lo..(at + 24).min(want.len())],
    );
}

#[test]
fn emitted_decode_encode_is_byte_identical() {
    let (bytes, _stats) = emit_src(FLOW_SRC);
    let decoded = decode_abc(&bytes).expect("decode emitted ABC");
    assert_eq!(decoded.major, 46);
    assert!(!decoded.methods.is_empty());
    assert!(!decoded.bodies.is_empty());
    assert!(!decoded.scripts.is_empty());
    let re_encoded = encode_abc(&decoded).expect("encode structured model");
    assert_bytes_eq(&re_encoded, &bytes);
}

#[test]
fn emitted_swf_conversion_round_trip_is_byte_identical() {
    let (bytes, _stats) = emit_src(FLOW_SRC);
    // structured -> swf -> structured -> bytes
    let decoded = decode_abc(&bytes).expect("decode");
    let swf_abc = decoded.to_swf_abc().expect("to swf");
    let back = Abc::from_swf_abc(&swf_abc).expect("from swf");
    assert_bytes_eq(&encode_abc(&back).expect("re-encode"), &bytes);
    // swf (via the ruffle reader) -> structured -> bytes
    let ruffle = ruffle_abc(&bytes);
    let from_ruffle = Abc::from_swf_abc(&ruffle).expect("from ruffle abc");
    assert_bytes_eq(&encode_abc(&from_ruffle).expect("encode"), &bytes);
}

#[test]
fn synthetic_method_bodies_round_trip_byte_identical() {
    // Java `AbcCompiler.copyBytecodes` copies each method body's bytecode
    // unchanged into the compilation unit (AbcCompiler.java:597). Assert
    // the same fidelity on a synthetic class: decoded body bytes survive
    // a decode → encode → decode cycle untouched.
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
