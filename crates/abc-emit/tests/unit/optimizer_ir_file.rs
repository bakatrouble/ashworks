//! Whole-file optimizer IR tests: structured decode → IR → emit →
//! verify → encode, the reported opt-in entry point, and a real
//! emitter-produced program (try/catch, loop, switch).

use ash_abc_core::OptimizeConfig;
use ash_abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use ash_abc_core::optimizer::file::{decode_abc_ir, optimize_abc, round_trip_abc};
use ash_abc_core::reader::Writer;
use ash_abc_core::verify::verify_abc;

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
    let structured = ash_abc_core::structured::decode_abc(&out).expect("structured");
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
    let cfg = OptimizeConfig::new(true);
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
#[expect(
    clippy::cognitive_complexity,
    reason = "round-trip plus reported-entry checks in one real-program scenario"
)]
fn real_emitter_program_round_trips() {
    let src = "package { public class C { \
               public function C() {} \
               public function f(n:int):int { \
                 var s:int = 0; \
                 try { for (var i:int = 0; i < n; i++) { s += i; } } \
                 catch (e:Error) { s = -1; } \
                 switch (n) { case 1: s += 10; break; default: s += 20; } \
                 return s; } } }";
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let (bytes, _stats) = ash_abc_emit::emit_program(&prog).expect("fixture must emit");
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
    // The reported entry point agrees with `optimize_abc` on a real
    // program. Stage 3 passes may thread jumps the emitter produced,
    // so the optimized bytes can differ from the identity round-trip;
    // the report must then match the verified stats exactly.
    let cfg = OptimizeConfig::new(true);
    let (bytes2, report2) = cfg.optimize_reported(&bytes).expect("reported");
    let (bytes3, stats) = optimize_abc(&bytes).expect("optimize_abc");
    assert_eq!(bytes2, bytes3);
    assert_eq!(report2.bodies, stats.bodies as usize);
    assert_eq!(report2.applied_transforms, stats.any_change());
    assert_eq!(report2.nops_removed, stats.nops_removed);
    assert_eq!(report2.jumps_threaded, stats.jumps_threaded);
    assert_eq!(report2.jumps_removed, stats.jumps_removed);
    assert_eq!(report2.dead_removed, stats.dead_removed);
    let verified2 = verify_abc(&bytes2).expect("optimized decodes");
    assert!(verified2.is_ok(), "failures: {:?}", verified2.failures);
    if report2.applied_transforms {
        assert!(!report2.applied_pass_names().is_empty());
    } else {
        // Stage 4 policy: ran-but-unchanged returns the original
        // input bytes (not a canonical re-encode), so optimizer-on
        // with nothing to fire is byte-identical to optimizer-off.
        assert_eq!(bytes2, bytes, "no transforms => original input bytes");
        assert_eq!(report2.outcome, ash_abc_core::OptimizeOutcome::RanUnchanged);
    }
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one whole-file scenario: passes, idempotence and report checks"
)]
fn whole_file_optimize_applies_passes_and_is_idempotent() {
    // nop; jump->j2; nop; j2: jump->ret; pushnull; ret: returnvoid; dead
    let code = vec![
        0x02, 0x10, 1, 0, 0, 0x02, 0x10, 1, 0, 0, 0x20, 0x02, 0x47, 0x24, 1, 0x29, 0x47,
    ];
    // method 0 returns void (ret=1); body is void so final ret is returnvoid
    let file = abc_bytes(&[(0, code, 9, 9, vec![])], 1, 1);
    let (bytes, stats) = optimize_abc(&file).expect("optimize");
    assert!(stats.any_change(), "stats: {stats:?}");
    assert_eq!(stats.bodies, 1);
    assert_eq!(stats.transformed_bodies, 1);
    assert!(stats.nops_removed > 0 && stats.dead_removed > 0);
    let verified = verify_abc(&bytes).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
    let (_, after) = decode_abc_ir(&bytes).expect("decode optimized");
    // jump chain + nops + dead tail collapse to the single returnvoid
    assert_eq!(after[0].instrs.len(), 1);
    assert_eq!(after[0].instrs[0].op, 0x47);
    // second application: byte-identical, no further transforms
    let (bytes2, stats2) = optimize_abc(&bytes).expect("optimize again");
    assert_eq!(bytes2, bytes);
    assert!(!stats2.any_change(), "second run stats: {stats2:?}");
    // disabled config still passes the original bytes through untouched
    let cfg = OptimizeConfig::default();
    let (same, report) = cfg.optimize_reported(&file).expect("disabled");
    assert_eq!(same, file);
    assert!(!report.applied_transforms);
    assert_eq!(report.applied_pass_names().len(), 0);
    // enabled report names only passes that actually contributed
    let cfg = OptimizeConfig::new(true);
    let (_, report) = cfg.optimize_reported(&file).expect("enabled");
    assert!(report.applied_transforms);
    assert!(report.applied_pass_names().contains(&"nop-removal"));
    assert!(report.applied_pass_names().contains(&"dead-code"));
}
