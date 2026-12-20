//! Stage 3 optimizer pass tests: dead-code, jump simplification and
//! nop removal — positive cases, must-not-transform cases (loops,
//! handler entries, conditional/NaN branches, switch case order,
//! exception ranges that would empty), and emit+verify validity.

use ash_abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use ash_abc_core::optimizer::emit::emit_method_body;
use ash_abc_core::optimizer::ir::{IrError, TargetRef, decode_method_body};
use ash_abc_core::optimizer::passes::{
    optimize_method, remove_nops, remove_unreachable, simplify_jumps,
};
use ash_abc_core::verify::{ExceptionEntry, MethodBody, MethodInfo, verify_body};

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
fn decode(b: &MethodBody) -> ash_abc_core::optimizer::ir::IrMethod {
    decode_method_body(&pool(), 16, 1, b).expect("decode")
}
fn ops(ir: &ash_abc_core::optimizer::ir::IrMethod) -> Vec<u8> {
    ir.instrs.iter().map(|i| i.op).collect()
}
fn emit_code(info: MethodInfo, ir: &ash_abc_core::optimizer::ir::IrMethod) -> Vec<u8> {
    let emitted = emit_method_body(&pool(), ir).expect("emit");
    verify_body(&pool(), &info, &emitted, 4, 2).expect("emitted must verify");
    emitted.code
}
fn exc(from: u32, to: u32, target: u32) -> ExceptionEntry {
    ExceptionEntry {
        from,
        to,
        target,
        type_name: 2,
        name: 0,
    }
}

#[test]
fn dead_code_removes_after_return_including_trap() {
    // returnvoid; pushbyte 1; throw (dead trap)
    let ir = decode(&body(vec![0x47, 0x24, 1, 0x03]));
    let out = remove_unreachable(&pool(), &ir).expect("pass");
    assert!(out.changed);
    assert_eq!(ops(&out.ir), vec![0x47]);
    assert_eq!(emit_code(VOID, &out.ir), vec![0x47]);
}

#[test]
fn dead_code_preserves_try_handler() {
    // try{pushbyte 1; throw} handler{newcatch 0; pop; returnvoid} dead{...}
    let mut b = body(vec![
        0x24, 1, 0x03, 0x5a, 0, 0x29, 0x47, 0x24, 9, 0x29, 0x47,
    ]);
    b.exceptions = vec![exc(0, 3, 3)];
    let ir = decode(&b);
    let out = remove_unreachable(&pool(), &ir).expect("pass");
    assert_eq!(ops(&out.ir), vec![0x24, 0x03, 0x5a, 0x29, 0x47]);
    assert_eq!(out.ir.instrs[2].operands, vec![0], "newcatch index intact");
    assert_eq!(out.ir.exceptions.len(), 1);
    assert_eq!(out.ir.exceptions[0].handler_instr(), Some(2));
    assert_eq!(emit_code(VOID, &out.ir).len(), 7);
}

#[test]
fn dead_code_skips_when_exception_range_would_empty() {
    // returnvoid; try{pushbyte 1; pop} (unreachable) handler{newcatch; pop; ret}
    let mut b = body(vec![0x47, 0x24, 1, 0x29, 0x5a, 0, 0x29, 0x47]);
    b.exceptions = vec![exc(1, 4, 4)];
    let ir = decode(&b);
    let out = remove_unreachable(&pool(), &ir).expect("pass");
    assert!(!out.changed);
    assert!(out.skipped.is_some());
    assert_eq!(out.ir.instrs.len(), 6);
}

#[test]
fn loop_back_edge_is_never_touched() {
    // L: label; pushbyte 1; iffalse END; jump L; END: pushundefined; returnvalue
    let b = body(vec![
        0x09, 0x24, 1, 0x12, 4, 0, 0, 0x10, 0xf5, 0xff, 0xff, 0x21, 0x48,
    ]);
    let ir = decode(&b);
    let (out, stats) = optimize_method(&pool(), &ir).expect("passes");
    assert!(!stats.any_change(), "stats: {stats:?}");
    assert_eq!(out.instrs[3].branch, Some(TargetRef::Instr(0)));
    assert_eq!(ops(&out), ops(&ir));
}

#[test]
fn nop_removal_retargets_branch_to_nop() {
    // jump->nop; nop; pushundefined; returnvalue
    let ir = decode(&body(vec![0x10, 0, 0, 0, 0x02, 0x21, 0x48]));
    let out = remove_nops(&pool(), &ir).expect("pass");
    assert_eq!(out.removed, 1);
    assert_eq!(out.ir.instrs[0].branch, Some(TargetRef::Instr(1)));
    let out2 = simplify_jumps(&pool(), &out.ir).expect("pass");
    assert_eq!(ops(&out2.ir), vec![0x21, 0x48]);
    assert_eq!(emit_code(TYPED, &out2.ir), vec![0x21, 0x48]);
}

#[test]
fn nop_removal_keeps_exception_coverage() {
    // try{nop; pushbyte 1; throw} handler{newcatch 0; pop; returnvoid}
    let mut b = body(vec![0x02, 0x24, 1, 0x03, 0x5a, 0, 0x29, 0x47]);
    b.exceptions = vec![exc(0, 4, 4)];
    let ir = decode(&b);
    let out = remove_nops(&pool(), &ir).expect("pass");
    assert_eq!(ops(&out.ir), vec![0x24, 0x03, 0x5a, 0x29, 0x47]);
    assert_eq!(out.ir.exceptions[0].handler_instr(), Some(2));
    assert_eq!(emit_code(VOID, &out.ir).len(), 7);
}

#[test]
fn nop_only_exception_range_skips() {
    // try{nop} pushbyte; pop; jump END; handler{newcatch; pop; END: returnvoid}
    let mut b = body(vec![
        0x02, 0x24, 1, 0x29, 0x10, 3, 0, 0, 0x5a, 0, 0x29, 0x47,
    ]);
    b.exceptions = vec![exc(0, 1, 8)];
    let ir = decode(&b);
    let out = remove_nops(&pool(), &ir).expect("pass");
    assert!(!out.changed);
    assert!(out.skipped.is_some());
    assert_eq!(out.ir.instrs.len(), 7);
}

#[test]
fn jump_to_next_removed_but_conditional_to_next_kept() {
    let ir = decode(&body(vec![0x10, 0, 0, 0, 0x21, 0x48]));
    let out = simplify_jumps(&pool(), &ir).expect("pass");
    assert_eq!(out.removed, 1);
    assert_eq!(ops(&out.ir), vec![0x21, 0x48]);
    // pushtrue; iffalse->next; pushundefined; returnvalue
    let ir = decode(&body(vec![0x26, 0x12, 0, 0, 0, 0x21, 0x48]));
    let out = simplify_jumps(&pool(), &ir).expect("pass");
    assert!(!out.changed, "conditional-to-next must stay (operand pops)");
    assert_eq!(ops(&out.ir), vec![0x26, 0x12, 0x21, 0x48]);
}

#[test]
fn conditional_over_jump_threads_without_inverting() {
    // pushtrue; iffalse->J; pushundefined; returnvalue; J: jump->E; x; E: ret
    let ir = decode(&body(vec![
        0x26, 0x12, 2, 0, 0, 0x21, 0x48, 0x10, 1, 0, 0, 0x20, 0x21, 0x48,
    ]));
    let out = simplify_jumps(&pool(), &ir).expect("pass");
    assert_eq!(out.ir.instrs[1].op, 0x12, "iffalse opcode unchanged");
    assert_eq!(out.ir.instrs[1].branch, Some(TargetRef::Instr(6)));
    assert!(!emit_code(TYPED, &out.ir).is_empty());
}

#[test]
fn jump_cycles_are_not_threaded() {
    // jump self
    let ir = decode(&body(vec![0x10, 0xfc, 0xff, 0xff]));
    let out = simplify_jumps(&pool(), &ir).expect("pass");
    assert!(!out.changed);
    assert_eq!(out.ir.instrs[0].branch, Some(TargetRef::Instr(0)));
    // jump a<->b cycle: threading must not follow the cycle, but the
    // a->b edge is a jump-to-next, so step 2 removes it, leaving the
    // single self-loop. (Proves threading cycles terminate/no-op and
    // jump-to-next still applies.)
    let ir = decode(&body(vec![0x10, 0, 0, 0, 0x10, 0xf8, 0xff, 0xff]));
    let out = simplify_jumps(&pool(), &ir).expect("pass");
    assert_eq!(out.retargeted, 0);
    assert_eq!(ops(&out.ir), vec![0x10]);
    assert_eq!(out.ir.instrs[0].branch, Some(TargetRef::Instr(0)));
}

#[test]
fn threading_never_goes_through_handler_jump() {
    // jump->H; try{pushbyte; throw} H: jump->E; pushnull; E: pushundefined; ret
    let mut b = body(vec![
        0x10, 3, 0, 0, 0x24, 1, 0x03, 0x10, 1, 0, 0, 0x20, 0x21, 0x48,
    ]);
    b.exceptions = vec![exc(4, 7, 7)];
    let ir = decode(&b);
    let out = simplify_jumps(&pool(), &ir).expect("pass");
    assert!(!out.changed, "handler entry jump is a threading barrier");
    assert_eq!(out.ir.instrs[0].branch, Some(TargetRef::Instr(3)));
}

#[test]
fn switch_threading_reverts_when_case_order_would_break() {
    // pushbyte 0; switch def=4 cases=[2,3]; 2: jump->5; 3: pushundefined;
    // 4: pushnull; 5: pushundefined; 6: returnvalue
    // Threading case 2 -> 5 would order cases [5,3]; must revert.
    let code = vec![
        0x24, 0, 0x1b, 16, 0, 0, 1, 11, 0, 0, 15, 0, 0, 0x10, 2, 0, 0, 0x21, 0x20, 0x21, 0x48,
    ];
    let ir = decode(&body(code));
    let out = simplify_jumps(&pool(), &ir).expect("pass");
    assert!(!out.changed);
    let sw = out.ir.instrs[1].switch.as_ref().expect("switch");
    assert_eq!(sw.cases, vec![TargetRef::Instr(2), TargetRef::Instr(3)]);
    assert_eq!(sw.default, TargetRef::Instr(4));
}

#[test]
fn wide_branch_displacement_recomputed_after_nop_removal() {
    // jump over 300 nops to returnvoid
    let mut code = vec![0x10, 0x2c, 0x01, 0x00];
    code.extend(std::iter::repeat_n(0x02u8, 300));
    code.push(0x47);
    let ir = decode(&body(code));
    let (out, stats) = optimize_method(&pool(), &ir).expect("passes");
    assert_eq!(stats.nops_removed, 300);
    assert_eq!(emit_code(VOID, &out), vec![0x47]);
    // backward: label; 300 nops; pushbyte; iffalse END; jump label; END: ret
    let mut code = vec![0x09];
    code.extend(std::iter::repeat_n(0x02u8, 300));
    code.extend_from_slice(&[0x24, 1, 0x12, 4, 0, 0, 0x10, 0xc9, 0xfe, 0xff, 0x47]);
    let ir = decode(&body(code));
    let (out, _) = optimize_method(&pool(), &ir).expect("passes");
    assert_eq!(ops(&out), vec![0x09, 0x24, 0x12, 0x10, 0x47]);
    assert_eq!(out.instrs[3].branch, Some(TargetRef::Instr(0)));
    assert_eq!(out.instrs[2].branch, Some(TargetRef::Instr(4)));
    assert!(!emit_code(VOID, &out).is_empty());
}

#[test]
fn dynamic_property_preserved_dead_dynamic_removed() {
    // pushnull; getproperty x; pop; returnvoid; dead getproperty...
    let ir = decode(&body(vec![
        0x20, 0x66, 2, 0x29, 0x47, 0x20, 0x66, 2, 0x29, 0x03,
    ]));
    let (out, stats) = optimize_method(&pool(), &ir).expect("passes");
    assert!(stats.dead_removed > 0);
    assert_eq!(ops(&out), vec![0x20, 0x66, 0x29, 0x47]);
    let gp = out
        .instrs
        .iter()
        .find(|i| i.op == 0x66)
        .expect("getproperty");
    assert_eq!(gp.operands, vec![2]);
}

#[test]
fn nan_and_int_comparisons_not_inverted_or_removed() {
    // pushint 1; pop; pushnan; pushbyte 0; iflt->next; pushundefined; return
    let ir = decode(&body(vec![
        0x2d, 1, 0x29, 0x28, 0x24, 0, 0x0c, 0, 0, 0, 0x21, 0x48,
    ]));
    let out = simplify_jumps(&pool(), &ir).expect("pass");
    assert!(
        !out.changed,
        "iflt (NaN: !(a<b) != a>=b) must stay verbatim"
    );
    assert!(ops(&out.ir).contains(&0x0c));
    assert!(!ops(&out.ir).contains(&0x18), "no ifge inversion");
}

#[test]
fn scope_join_debug_and_stack_join_preserved() {
    // debug 0,name=2,slot=0,line=7; nop; returnvoid
    let ir = decode(&body(vec![0xef, 0, 2, 0, 7, 0x02, 0x47]));
    let out = remove_nops(&pool(), &ir).expect("pass");
    assert_eq!(ops(&out.ir), vec![0xef, 0x47]);
    let d = out.ir.instrs[0].debug.expect("debug kept");
    assert_eq!((d.kind, d.name, d.slot, d.line), (0, 2, 0, 7));
    // scope push/pop with initial depth 1: nothing to change
    let mut b = body(vec![0x64, 0x30, 0x1d, 0x47]);
    b.scope_depth = 1;
    let ir = decode(&b);
    let (out, stats) = optimize_method(&pool(), &ir).expect("passes");
    assert!(!stats.any_change());
    assert_eq!(emit_code(VOID, &out).len(), 4);
    // stack join at equal depths: nothing to change
    let ir = decode(&body(vec![0x26, 0x12, 3, 0, 0, 0x24, 2, 0x29, 0x21, 0x48]));
    let (out, stats) = optimize_method(&pool(), &ir).expect("passes");
    assert!(!stats.any_change());
    let join = out.blocks.iter().find(|blk| blk.start == 4).expect("join");
    assert_eq!(join.frame.entry.map(|f| f.stack_depth), Some(0));
}

#[test]
fn broken_ir_is_rejected_before_any_pass() {
    let mut ir = decode(&body(vec![0x24, 1, 0x29, 0x47]));
    ir.blocks[0]
        .successors
        .push(ash_abc_core::optimizer::ir::Edge {
            to_block: 7,
            kind: ash_abc_core::optimizer::ir::EdgeKind::Branch,
        });
    assert!(matches!(
        remove_nops(&pool(), &ir),
        Err(IrError::InvalidIr(_))
    ));
    assert!(matches!(
        simplify_jumps(&pool(), &ir),
        Err(IrError::InvalidIr(_))
    ));
    assert!(matches!(
        remove_unreachable(&pool(), &ir),
        Err(IrError::InvalidIr(_))
    ));
}

#[test]
fn optimize_method_combined_and_idempotent() {
    // nop; jump->j2; nop; j2: jump->n; pushnull; n: nop; pushundefined; ret; dead
    let ir = decode(&body(vec![
        0x02, 0x10, 1, 0, 0, 0x02, 0x10, 1, 0, 0, 0x20, 0x02, 0x21, 0x48, 0x24, 1, 0x03,
    ]));
    let (once, stats) = optimize_method(&pool(), &ir).expect("passes");
    assert!(stats.any_change(), "stats: {stats:?}");
    assert_eq!(ops(&once), vec![0x21, 0x48]);
    assert_eq!(emit_code(TYPED, &once), vec![0x21, 0x48]);
    let (twice, stats2) = optimize_method(&pool(), &once).expect("second run");
    assert!(!stats2.any_change(), "idempotent: {stats2:?}");
    assert!(once.same_instructions(&twice));
}
