//! Optimizer IR tests: decode/CFG invariants, exception edges, loops,
//! wide/switch offsets, malformed input, decode→emit→verify bodies.

use abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use abc_core::optimizer::analysis::validate;
use abc_core::optimizer::emit::emit_method_body;
use abc_core::optimizer::ir::{IrError, TargetRef, decode_method_body};
use abc_core::verify::{ExceptionEntry, MethodBody, MethodInfo, VerifyError, verify_body};

/// strings: 1="void", 2="x", 3="y"; namespaces: 1=public;
/// multinames: 1=QName(public,"void"), 2=x, 3=y, 4=RTQName("x").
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
            Multiname::RTQName { name: 2 },
        ],
    }
}
const VOID: MethodInfo = MethodInfo {
    return_type: 1,
    param_count: 0,
};
const TYPED: MethodInfo = MethodInfo {
    return_type: 2,
    param_count: 0,
};

fn body(code: Vec<u8>) -> MethodBody {
    MethodBody {
        method: 0,
        max_stack: 9,
        max_registers: 9,
        scope_depth: 0,
        max_scope: 9,
        code,
        exceptions: Vec::new(),
    }
}
fn decode(b: &MethodBody) -> Result<abc_core::optimizer::ir::IrMethod, IrError> {
    decode_method_body(&pool(), 16, 1, b)
}
/// decode→emit→verify→re-decode identity for one synthetic body.
fn round_trip(info: MethodInfo, b: &MethodBody) {
    let ir = decode(b).expect("decode");
    validate(&ir).expect("validate decoded IR");
    let emitted = emit_method_body(&pool(), &ir).expect("emit");
    verify_body(&pool(), &info, &emitted, 4, 2).expect("emitted body must verify");
    let again = decode(&emitted).expect("re-decode emitted");
    assert!(ir.same_instructions(&again), "instruction stream changed");
}
#[test]
fn straightline_blocks_frames_and_headers() {
    // pushbyte 1; setlocal 0; pushbyte 2; returnvalue (typed)
    let b = body(vec![0x24, 1, 0x63, 0, 0x24, 2, 0x48]);
    round_trip(TYPED, &b);
    let ir = decode(&b).expect("decode");
    assert_eq!(ir.blocks.len(), 1);
    assert!(ir.blocks[0].reachable);
    assert_eq!(ir.instr_frames[0].map(|f| f.stack_depth), Some(0));
    assert_eq!(ir.instr_frames[2].map(|f| f.stack_depth), Some(0));
    assert_eq!(ir.peaks.peak_stack, 1);
    let emitted = emit_method_body(&pool(), &ir).expect("emit");
    // Headers recomputed from the IR, not the inflated receipts (9).
    assert_eq!(emitted.max_stack, 1);
    assert_eq!(emitted.max_registers, 1); // floor 1, local 0 used
    assert_eq!(emitted.max_scope, 0);
}
#[test]
fn loop_back_edge_cfg() {
    // L: pushbyte 1; iffalse END; jump L; END: pushundefined; returnvalue
    let b = body(vec![
        0x09, 0x24, 1, 0x12, 4, 0, 0, 0x10, 0xf5, 0xff, 0xff, 0x21, 0x48,
    ]);
    round_trip(TYPED, &b);
    let ir = decode(&b).expect("decode");
    assert!(ir.blocks.len() >= 3, "blocks: {:?}", ir.blocks.len());
    let jump = &ir.instrs[3];
    assert_eq!(jump.branch, Some(TargetRef::Instr(0)));
    assert!(ir.blocks.iter().all(|blk| blk.reachable));
    for blk in &ir.blocks {
        assert_eq!(ir.block_of(blk.start), ir.block_of(blk.start));
    }
}
#[test]
fn join_stack_depths_agree() {
    // pushtrue; iffalse L; pushbyte 2; pop; L: pushundefined; returnvalue
    let b = body(vec![0x26, 0x12, 3, 0, 0, 0x24, 2, 0x29, 0x21, 0x48]);
    round_trip(TYPED, &b);
    let ir = decode(&b).expect("decode");
    // Join block starts at pushundefined (instr 4), entry depth 0.
    let join = ir
        .blocks
        .iter()
        .find(|blk| blk.start == 4)
        .expect("join block");
    assert_eq!(join.frame.entry.map(|f| f.stack_depth), Some(0));
}

#[test]
fn scope_push_pop_frames_and_headers() {
    // scope_depth=1: getglobalscope; pushscope; popscope; returnvoid
    // (pushscope pops the operand, pushes a scope: depth back to 0)
    let mut b = body(vec![0x64, 0x30, 0x1d, 0x47]);
    b.scope_depth = 1;
    round_trip(VOID, &b);
    let ir = decode(&b).expect("decode");
    assert_eq!(ir.instr_frames[2].map(|f| f.scope_depth), Some(2));
    assert_eq!(ir.peaks.peak_scope, 2);
    let emitted = emit_method_body(&pool(), &ir).expect("emit");
    assert_eq!(emitted.scope_depth, 1, "initial depth preserved");
    assert_eq!(emitted.max_scope, 2, "peak recomputed");
}

#[test]
fn exception_edges_and_handler_frame() {
    // try{ pushbyte 1; throw } handler{ newcatch 0; pop; returnvoid }
    let mut b = body(vec![0x24, 1, 0x03, 0x5a, 0, 0x29, 0x47]);
    b.exceptions = vec![ExceptionEntry {
        from: 0,
        to: 3,
        target: 3,
        type_name: 2,
        name: 0,
    }];
    round_trip(VOID, &b);
    let ir = decode(&b).expect("decode");
    assert_eq!(ir.exceptions.len(), 1);
    assert_eq!(ir.exceptions[0].handler_instr(), Some(2));
    let handler = ir
        .blocks
        .iter()
        .find(|blk| blk.start == 2)
        .expect("handler block");
    assert!(handler.reachable);
    assert_eq!(handler.frame.entry.map(|f| f.stack_depth), Some(1));
    assert!(!ir.blocks[0].covering_exceptions.is_empty());
    let emitted = emit_method_body(&pool(), &ir).expect("emit");
    assert_eq!(emitted.exceptions[0].from, 0);
    assert_eq!(emitted.exceptions[0].to, 3);
    assert_eq!(emitted.exceptions[0].target, 3);
    assert_eq!(emitted.exceptions[0].type_name, 2);
}

#[test]
fn exception_offsets_recomputed_after_canonicalization() {
    // pushshort 1 in non-minimal u30 (2 bytes) inside try range; the
    // canonical emit shrinks it, so `to`/`target` must shift by one.
    let mut b = body(vec![0x25, 0x81, 0x00, 0x03, 0x5a, 0, 0x29, 0x47]);
    let exc = ExceptionEntry {
        from: 0,
        to: 4,
        target: 4,
        type_name: 2,
        name: 0,
    };
    b.exceptions = vec![exc];
    round_trip(VOID, &b);
    let ir = decode(&b).expect("decode");
    let emitted = emit_method_body(&pool(), &ir).expect("emit");
    // Decode-back: instruction stream unchanged; only offsets moved.
    let again = decode(&emitted).expect("re-decode emitted");
    assert!(ir.same_instructions(&again), "instruction stream changed");
    assert_eq!(emitted.exceptions[0].to, 3);
    assert_eq!(emitted.exceptions[0].target, 3);
}

#[test]
fn lookupswitch_round_trip() {
    // pushbyte 0; lookupswitch def->END cases=[END, END]; END: ret
    let b = body(vec![
        0x24, 0, 0x1b, 11, 0, 0, 1, 11, 0, 0, 11, 0, 0, 0x21, 0x48,
    ]);
    round_trip(TYPED, &b);
    let ir = decode(&b).expect("decode");
    let sw = ir.instrs[1].switch.as_ref().expect("switch");
    assert_eq!(sw.cases.len(), 2);
    assert!(sw.cases.iter().all(|c| *c == TargetRef::Instr(2)));
}

#[test]
fn lookupswitch_unsorted_cases_rejected() {
    // cases displacements 11 then 0 (decreasing) — decode must fail.
    let b = body(vec![
        0x24, 0, 0x1b, 11, 0, 0, 1, 11, 0, 0, 0, 0, 0, 0x21, 0x48,
    ]);
    match decode(&b) {
        Err(IrError::InvalidIr(m)) => assert!(m.contains("unsorted"), "{m}"),
        other => panic!("expected unsorted InvalidIr, got {other:?}"),
    }
}

#[test]
fn wide_forward_and_backward_branches() {
    // jump over 300 nops to returnvoid: s24 displacement > 255.
    let mut code = vec![0x10, 0, 0, 0];
    // target pc = 4 + 300 = 304; disp = 304 - 4 = 300
    code[1] = 0x2c;
    code[2] = 0x01;
    code.extend(std::iter::repeat_n(0x02u8, 300)); // nop
    code.push(0x47);
    let b = body(code);
    round_trip(VOID, &b);
    // backward: L: <300 nops> pushbyte 1; iffalse END; jump L; END: returnvoid
    let mut code = vec![0x09];
    code.extend(std::iter::repeat_n(0x02u8, 300));
    code.extend_from_slice(&[0x24, 1]); // pushbyte (2)
    // iffalse at pc 303 (instr after next), disp to END
    // layout: 0 label, 1..301 nop(300), 301 pushbyte(2b), 303 iffalse(4b),
    // 307 jump(4b), 311 returnvoid. iffalse disp = 311-307 = 4.
    // jump disp = 0 - 311 = -311.
    code.extend_from_slice(&[0x12, 4, 0, 0]);
    code.extend_from_slice(&[0x10, 0xc9, 0xfe, 0xff]); // -311 = 0xff_fec9
    code.push(0x47);
    let b = body(code);
    round_trip(VOID, &b);
}

#[test]
fn implicit_locals_and_hasnext2_recompute_max_locals() {
    // getlocal3; setlocal3; returnvoid with floor 1 → max_locals 4.
    let b = body(vec![0xd3, 0xd7, 0x47]);
    let ir = decode(&b).expect("decode");
    let emitted = emit_method_body(&pool(), &ir).expect("emit");
    assert_eq!(emitted.max_registers, 4);
    round_trip(VOID, &b);
    // hasnext2 r1, r2; pop; returnvoid → max_locals >= 3.
    let b = body(vec![0x32, 1, 2, 0x29, 0x47]);
    let ir = decode(&b).expect("decode");
    let emitted = emit_method_body(&pool(), &ir).expect("emit");
    assert_eq!(emitted.max_registers, 3);
    round_trip(VOID, &b);
    // local_floor wins over used registers (params exist).
    let ir2 = decode_method_body(&pool(), 16, 5, &body(vec![0x47])).expect("decode");
    assert_eq!(
        emit_method_body(&pool(), &ir2).expect("emit").max_registers,
        5
    );
}

#[test]
fn debug_operands_round_trip() {
    // debug 0, name=2, slot=0, line=7; returnvoid
    let b = body(vec![0xef, 0, 2, 0, 7, 0x47]);
    round_trip(VOID, &b);
    // Decode-back: debug operands survive emit (stream equality).
    let ir = decode(&b).expect("decode");
    let emitted = emit_method_body(&pool(), &ir).expect("emit");
    let again = decode(&emitted).expect("re-decode emitted");
    assert!(ir.same_instructions(&again), "debug instruction changed");
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one bounded-error case table; splitting would hide the contract"
)]
fn malformed_and_unsupported_fail_bounded() {
    assert!(matches!(decode(&body(vec![])), Err(IrError::EmptyBody)));
    assert!(matches!(
        decode(&body(vec![0x00])),
        Err(IrError::Decode(VerifyError::UnknownOpcode {
            opcode: 0,
            ..
        }))
    ));
    assert!(matches!(
        decode(&body(vec![0x2c])),
        Err(IrError::Decode(VerifyError::TruncatedOperand { .. }))
    ));
    // Stack underflow and fall-off-end are frame errors, not panics.
    assert!(matches!(
        decode(&body(vec![0x29, 0x47])),
        Err(IrError::Frame(_))
    ));
    assert!(matches!(
        decode(&body(vec![0x24, 1])),
        Err(IrError::Frame(_))
    ));
    // Reachable jump into its own operand (misaligned).
    let b = body(vec![0x10, 0xfe, 0xff, 0xff, 0x47]);
    assert!(matches!(
        decode(&b),
        Err(IrError::MisalignedTarget { target: 2, .. })
    ));
    // Reachable jump to code end.
    let b = body(vec![0x10, 0, 0, 0]);
    assert!(matches!(decode(&b), Err(IrError::MisalignedTarget { .. })));
    // Version-gated numeric pushes are refused, not guessed.
    assert!(matches!(
        decode(&body(vec![0x33, 1, 0x29, 0x47])),
        Err(IrError::UnsupportedOpcode { opcode: 0x33, .. })
    ));
    assert!(matches!(
        decode(&body(vec![0x22, 1, 0x29, 0x47])),
        Err(IrError::UnsupportedOpcode { opcode: 0x22, .. })
    ));
    // convert_m_p: operand only at minor >= 17.
    let b = body(vec![0x20, 0x7a, 5, 0x47]);
    assert!(matches!(
        decode(&b),
        Err(IrError::UnsupportedOpcode { opcode: 0x7a, .. })
    ));
    let ir = decode_method_body(&pool(), 17, 1, &b).expect("minor 17 convert_m_p");
    let emitted = emit_method_body(&pool(), &ir).expect("emit");
    verify_body(&pool(), &VOID, &emitted, 4, 2).expect("verify");
    // Bad exception geometry.
    let mut b = body(vec![0x24, 1, 0x29, 0x47]);
    b.exceptions = vec![ExceptionEntry {
        from: 1,
        to: 3,
        target: 3,
        type_name: 0,
        name: 0,
    }];
    assert!(matches!(decode(&b), Err(IrError::InvalidException { .. })));
    let mut b = body(vec![0x24, 1, 0x29, 0x47]);
    b.exceptions = vec![ExceptionEntry {
        from: 0,
        to: 4,
        target: 4,
        type_name: 0,
        name: 0,
    }];
    assert!(matches!(decode(&b), Err(IrError::InvalidException { .. })));
}

#[test]
fn unreachable_beyond_code_branch_emits_nothing() {
    // returnvoid; jump->99 (dead). Verifier tolerates dead jumps;
    // IR decode keeps the target, emit refuses rather than guessing.
    let b = body(vec![0x47, 0x10, 94, 0, 0]);
    verify_body(&pool(), &VOID, &b, 4, 2).expect("verifier tolerates dead jump");
    let ir = decode(&b).expect("decode keeps unreachable target");
    assert_eq!(ir.instrs[1].branch, Some(TargetRef::BeyondCode(99)));
    assert!(!ir.blocks.iter().all(|blk| blk.reachable));
    assert!(matches!(
        emit_method_body(&pool(), &ir),
        Err(IrError::BranchOutOfRange { .. })
    ));
}

#[test]
fn hand_broken_ir_fails_validation_and_emit() {
    let b = body(vec![0x24, 1, 0x29, 0x47]);
    let mut ir = decode(&b).expect("decode");
    ir.blocks[0].successors.push(abc_core::optimizer::ir::Edge {
        to_block: 7,
        kind: abc_core::optimizer::ir::EdgeKind::Branch,
    });
    assert!(matches!(validate(&ir), Err(IrError::InvalidIr(_))));
    assert!(emit_method_body(&pool(), &ir).is_err());
    // Operand arity breakage is caught too.
    let mut ir = decode(&b).expect("decode");
    ir.instrs[0].operands.clear();
    assert!(matches!(validate(&ir), Err(IrError::InvalidIr(_))));
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "deterministic corruption sweep; splitting would hide the point"
)]
fn every_truncation_fails_or_round_trips_without_panic() {
    let mut b = body(vec![0x24, 1, 0x63, 0, 0x26, 0x12, 3, 0, 0, 0x21, 0x48]);
    b.exceptions = vec![ExceptionEntry {
        from: 0,
        to: 2,
        target: 9,
        type_name: 2,
        name: 0,
    }];
    for n in 0..b.code.len() {
        let mut t = b.clone();
        t.code.truncate(n);
        let _ = decode(&t);
    }
    // Deterministic single-byte corruptions of a good body.
    let good = body(vec![0x26, 0x12, 3, 0, 0, 0x24, 2, 0x29, 0x21, 0x48]);
    let mut state: u32 = 0x2545_f491;
    for i in 0..good.code.len() {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mut t = good.clone();
        t.code[i] ^= u8::try_from((state >> 24) & 0xff).unwrap_or(0xff) | 1;
        let _ = decode(&t);
        if let Ok(ir) = decode(&t) {
            let _ = emit_method_body(&pool(), &ir);
        }
    }
}
