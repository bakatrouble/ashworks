//! Whole-file optimizer IR tests: structured decode → IR → emit →
//! verify → encode, the reported opt-in entry point, and a real
//! emitter-produced program (try/catch, loop, switch).

use abc::OptimizeConfig;
use abc::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use abc::optimizer::file::{decode_abc_ir, round_trip_abc};
use abc::reader::Writer;
use abc::verify::verify_abc;

fn pool() -> ConstantPool {
    ConstantPool {
        ints: vec![0, 42],
        uints: vec![0, 7],
        doubles: vec![0, 0],
        decimals: None,
        strings: vec![Vec::new(), b"void".to_vec(), b"x".to_vec(), b"y".to_vec()],
        namespaces: vec![(0, 0), (C_PACKAGE_NS, 0)],
        ns_sets: vec![Vec::new()],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 1 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
        ],
    }
}

type BodySpec = (u32, Vec<u8>, u32, u32, Vec<(u32, u32, u32, u32, u32)>);

/// Assemble a minimal ABC file: `methods` records returning `ret`,
/// bodies are `(method, code, max_stack, max_regs, exceptions)` with
/// exceptions as `(from, to, target, type_name, name)`.
fn abc_bytes(bodies: &[BodySpec], methods: u32, ret: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u16(16);
    w.write_u16(46);
    pool().encode(&mut w);
    w.write_u30(methods);
    for _ in 0..methods {
        w.write_u30(0);
        w.write_u30(ret);
        w.write_u30(0);
        w.write_u8(0);
    }
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(u32::try_from(bodies.len()).unwrap_or(u32::MAX));
    for (m, code, ms, mr, exs) in bodies {
        w.write_u30(*m);
        w.write_u30(*ms);
        w.write_u30(*mr);
        w.write_u30(0);
        w.write_u30(0);
        w.write_u30(u32::try_from(code.len()).unwrap_or(u32::MAX));
        w.write_bytes(code);
        w.write_u30(u32::try_from(exs.len()).unwrap_or(u32::MAX));
        for (f, t, tg, tn, n) in exs {
            w.write_u30(*f);
            w.write_u30(*t);
            w.write_u30(*tg);
            w.write_u30(*tn);
            w.write_u30(*n);
        }
        w.write_u30(0);
    }
    w.into_inner()
}

#[test]
fn whole_file_round_trip_preserves_instructions() {
    // body 0 (void): try{ pushbyte 1; throw } catch{ newcatch 0; pop }
    // body 1 (void): loop with back-edge, then returnvoid
    let file = abc_bytes(
        &[
            (
                0,
                vec![0x24, 1, 0x03, 0x5a, 0, 0x29, 0x47],
                9,
                9,
                vec![(0, 3, 3, 2, 0)],
            ),
            (
                1,
                vec![0x09, 0x24, 1, 0x12, 4, 0, 0, 0x10, 0xf5, 0xff, 0xff, 0x47],
                9,
                9,
                vec![],
            ),
        ],
        2,
        1,
    );
    let out = round_trip_abc(&file).expect("round trip");
    let report = verify_abc(&out).expect("output decodes");
    assert!(report.is_ok(), "failures: {:?}", report.failures);
    let (_, before) = decode_abc_ir(&file).expect("decode input");
    let (_, after) = decode_abc_ir(&out).expect("decode output");
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().zip(&after) {
        assert!(a.same_instructions(b), "body {} changed", a.method);
    }
    // Headers recomputed: inflated 9s shrink to analysis peaks.
    let structured = abc::structured::decode_abc(&out).expect("structured");
    assert_eq!(structured.bodies[0].max_stack, 2);
}

#[test]
fn whole_file_unsupported_body_is_loud_error() {
    // pushdecimal inside a file body: round-trip must refuse.
    let file = abc_bytes(&[(0, vec![0x33, 1, 0x29, 0x47], 1, 1, vec![])], 1, 1);
    assert!(round_trip_abc(&file).is_err());
    // Garbage is a decode error, never a panic or silent pass.
    assert!(round_trip_abc(&[1, 2, 3]).is_err());
    assert!(round_trip_abc(&[]).is_err());
}

#[test]
fn truncations_and_corruptions_never_panic() {
    let file = abc_bytes(&[(0, vec![0x20, 0x47], 1, 1, vec![])], 1, 1);
    for n in 0..file.len() {
        let _ = round_trip_abc(&file[..n]);
    }
    let mut state: u32 = 0x1234_5678;
    for i in 0..file.len() {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mut bytes = file.clone();
        bytes[i] ^= u8::try_from((state >> 24) & 0xff).unwrap_or(0xff) | 1;
        let _ = round_trip_abc(&bytes);
    }
}

#[test]
fn opt_in_entry_point_reports_no_transforms() {
    let file = abc_bytes(&[(0, vec![0x20, 0x47], 1, 1, vec![])], 1, 1);
    // Default off: pass-through, byte-identical, no claim.
    let cfg = OptimizeConfig::default();
    let (bytes, report) = cfg.optimize_reported(&file).expect("disabled");
    assert_eq!(bytes, file);
    assert!(!report.requested);
    assert!(!report.applied_transforms);
    assert_eq!(report.bodies, 0);
    // mxmlc flag wiring still forces effective-off (compiler default).
    let (cfg, requested) = OptimizeConfig::from_mxmlc_flag(true);
    assert!(requested);
    assert!(!cfg.enabled);
    assert_eq!(cfg.optimize(&file).expect("off is identity"), file);
    // Explicit opt-in: real IR round-trip, honestly untransformed.
    let cfg = OptimizeConfig { enabled: true };
    let (bytes, report) = cfg.optimize_reported(&file).expect("enabled round trip");
    assert!(report.requested);
    assert!(
        !report.applied_transforms,
        "stage 1-2 applies no transforms"
    );
    assert_eq!(report.bodies, 1);
    assert_eq!(report.bytes_in, file.len());
    assert_eq!(report.bytes_out, bytes.len());
    let verified = verify_abc(&bytes).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
    // Enabled on garbage errors loudly (existing contract).
    assert!(cfg.optimize(&[1, 2, 3]).is_err());
}

#[test]
fn real_emitter_program_round_trips() {
    let src = "package { public class C { \
               public function C() {} \
               public function f(n:int):int { \
                 var s:int = 0; \
                 try { for (var i:int = 0; i < n; i++) { s += i; } } \
                 catch (e:Error) { s = -1; } \
                 switch (n) { case 1: s += 10; break; default: s += 20; } \
                 return s; } } }";
    let prog = asc_frontend::parser::parse(src).expect("fixture must parse");
    let (bytes, _stats) = abc::emit_program(&prog).expect("fixture must emit");
    let out = round_trip_abc(&bytes).expect("IR round trip of emitted program");
    let report = verify_abc(&out).expect("output decodes");
    assert!(report.is_ok(), "failures: {:?}", report.failures);
    let (_, before) = decode_abc_ir(&bytes).expect("decode emitted");
    let (_, after) = decode_abc_ir(&out).expect("decode round-tripped");
    assert_eq!(before.len(), after.len());
    assert!(!before.is_empty());
    for (a, b) in before.iter().zip(&after) {
        assert!(
            a.same_instructions(b),
            "body for method {} changed",
            a.method
        );
    }
    // The reported entry point agrees on a real program.
    let cfg = OptimizeConfig { enabled: true };
    let (bytes2, report2) = cfg.optimize_reported(&bytes).expect("reported");
    assert_eq!(bytes2, out);
    assert_eq!(report2.bodies, before.len());
    assert!(!report2.applied_transforms);
}
