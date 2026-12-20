//! Pure-pop elimination tests: every closed-list producer fires,
//! near-miss shapes (dynamic/coercing/scope producers, debug in
//! between, branch/coverage boundaries, handler targets,
//! exact-pair exception ranges, unreachable pairs) never fire,
//! and whole-file reporting counts only verified removals.

use ash_abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use ash_abc_core::optimizer::emit::emit_method_body;
use ash_abc_core::optimizer::ir::{IrError, TargetRef, decode_method_body};
use ash_abc_core::optimizer::passes::optimize_method_with;
use ash_abc_core::optimizer::pure_pop::remove_pure_pops;
use ash_abc_core::reader::Writer;
use ash_abc_core::verify::{ExceptionEntry, MethodBody, MethodInfo, verify_abc, verify_body};
use ash_abc_core::{OptimizeConfig, OptimizeOutcome, OptimizePass, PassSelection};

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
fn assert_unchanged(code: Vec<u8>, exceptions: Vec<ExceptionEntry>) {
    let mut b = body(code);
    b.exceptions = exceptions;
    let ir = decode(&b);
    let before = ops(&ir);
    let out = remove_pure_pops(&pool(), &ir).expect("pass");
    assert!(!out.changed, "must not fire on ops {before:x?}");
    assert_eq!(ops(&out.ir), before);
}

#[test]
fn pure_push_families_all_removed_and_verify() {
    // One pair per closed-list push producer, then returnvoid.
    let producers: [&[u8]; 12] = [
        &[0x20],
        &[0x21],
        &[0x24, 1],
        &[0x25, 2],
        &[0x26],
        &[0x27],
        &[0x28],
        &[0x2c, 2],
        &[0x2d, 1],
        &[0x2e, 1],
        &[0x2f, 1],
        &[0x31, 1],
    ];
    let mut code = Vec::new();
    for p in producers {
        code.extend_from_slice(p);
        code.push(0x29); // pop
    }
    code.push(0x47);
    let ir = decode(&body(code));
    let out = remove_pure_pops(&pool(), &ir).expect("pass");
    assert!(out.changed);
    assert_eq!(out.removed, 24, "12 pairs x 2 instructions");
    assert_eq!(ops(&out.ir), vec![0x47]);
    assert_eq!(emit_code(VOID, &out.ir), vec![0x47]);
    let (_, stats) = optimize_method_with(&pool(), &ir, PassSelection::only(OptimizePass::PurePop))
        .expect("driver");
    assert_eq!(stats.pure_pops_removed, 12);
    assert!(stats.ran_passes.contains(OptimizePass::PurePop));
}

#[test]
fn getlocal_forms_removed_and_verify() {
    // getlocal 2; pop; getlocal0..3 each popped; returnvoid.
    let ir = decode(&body(vec![
        0x62, 2, 0x29, 0xd0, 0x29, 0xd1, 0x29, 0xd2, 0x29, 0xd3, 0x29, 0x47,
    ]));
    let out = remove_pure_pops(&pool(), &ir).expect("pass");
    assert_eq!(out.removed, 10, "5 pairs x 2 instructions");
    assert_eq!(ops(&out.ir), vec![0x47]);
    assert_eq!(emit_code(VOID, &out.ir), vec![0x47]);
}

#[test]
fn only_popped_producer_removed_survivor_value_kept() {
    // pushbyte 1; pushbyte 2; pop; returnvalue -> returns 1.
    let ir = decode(&body(vec![0x24, 1, 0x24, 2, 0x29, 0x48]));
    let out = remove_pure_pops(&pool(), &ir).expect("pass");
    assert_eq!(ops(&out.ir), vec![0x24, 0x48]);
    assert_eq!(out.ir.instrs[0].operands, vec![1]);
    assert_eq!(emit_code(TYPED, &out.ir), vec![0x24, 1, 0x48]);
}

#[test]
fn branch_to_producer_retargets_after_pop() {
    // jump->producer; producer: pushbyte 1; pop; pushundefined; ret
    let ir = decode(&body(vec![0x10, 0, 0, 0, 0x24, 1, 0x29, 0x21, 0x48]));
    let out = remove_pure_pops(&pool(), &ir).expect("pass");
    assert_eq!(ops(&out.ir), vec![0x10, 0x21, 0x48]);
    assert_eq!(out.ir.instrs[0].branch, Some(TargetRef::Instr(1)));
    assert!(!emit_code(TYPED, &out.ir).is_empty());
}

#[test]
fn pure_pair_inside_try_keeps_coverage_and_handler() {
    // try{pushbyte 1; pop; pushbyte 2; throw} handler{newcatch 0; pop; ret}
    let mut b = body(vec![0x24, 1, 0x29, 0x24, 2, 0x03, 0x5a, 0, 0x29, 0x47]);
    b.exceptions = vec![exc(0, 6, 6)];
    let ir = decode(&b);
    let out = remove_pure_pops(&pool(), &ir).expect("pass");
    assert!(out.changed);
    assert_eq!(ops(&out.ir), vec![0x24, 0x03, 0x5a, 0x29, 0x47]);
    assert_eq!(out.ir.instrs[2].operands, vec![0], "newcatch index intact");
    assert_eq!(out.ir.exceptions.len(), 1);
    assert_eq!(out.ir.exceptions[0].handler_instr(), Some(2));
    assert_eq!(emit_code(VOID, &out.ir).len(), 7);
}

#[test]
fn dynamic_coercing_and_scope_shapes_never_fire() {
    // getproperty can throw / invoke a getter: producer not pure.
    assert_unchanged(vec![0x20, 0x66, 2, 0x29, 0x47], vec![]);
    // findpropstrict performs a scope search that can throw.
    assert_unchanged(vec![0x5d, 2, 0x29, 0x47], vec![]);
    // convert_i between producer and pop can coerce (user code).
    assert_unchanged(vec![0x2d, 1, 0x73, 0x29, 0x47], vec![]);
    // pushscope changes the scope stack; a following pop is not a pair.
    assert_unchanged(vec![0x24, 1, 0x24, 2, 0x30, 0x29, 0x1d, 0x47], vec![]);
    // bkpt (0xf3) is an explicit debugger stop: the scan does not
    // look through it.
    assert_unchanged(vec![0x24, 1, 0xf3, 0x29, 0x47], vec![]);
}

#[test]
fn look_through_debug_label_nop_keeps_annotations_and_verifies() {
    // pushbyte 1; debug(kind0,name2,slot0,line7); label; nop; pop;
    // returnvoid -- producer+pop removed, annotations kept in place.
    let ir = decode(&body(vec![
        0x24, 1, 0xef, 0, 2, 0, 7, 0x09, 0x02, 0x29, 0x47,
    ]));
    let out = remove_pure_pops(&pool(), &ir).expect("pass");
    assert!(out.changed);
    assert_eq!(out.removed, 2, "producer + pop only");
    assert_eq!(ops(&out.ir), vec![0xef, 0x09, 0x02, 0x47]);
    assert_eq!(
        emit_code(VOID, &out.ir),
        vec![0xef, 0, 2, 0, 7, 0x09, 0x02, 0x47]
    );
    // debugline (0xf0, u30 operand) is in the look-through set too.
    let ir = decode(&body(vec![0x24, 1, 0xf0, 7, 0x29, 0x47]));
    let out = remove_pure_pops(&pool(), &ir).expect("pass");
    assert!(out.changed);
    assert_eq!(ops(&out.ir), vec![0xf0, 0x47]);
    assert_eq!(emit_code(VOID, &out.ir), vec![0xf0, 7, 0x47]);
}

#[test]
fn look_through_never_crosses_coercion_or_block_boundary() {
    // convert_i between producer and pop still declines (the scan
    // stops at the first non-annotation instruction).
    assert_unchanged(vec![0x24, 1, 0x73, 0x29, 0x47], vec![]);
    // Jump onto the pop after a look-through run: the scan stops
    // at the jump (not a pop), so the pair declines.
    assert_unchanged(
        vec![0x24, 1, 0xef, 0, 2, 0, 7, 0x10, 0, 0, 0, 0x29, 0x47],
        vec![],
    );
}

#[test]
fn branch_to_pop_and_coverage_boundary_never_fire() {
    // pushbyte 1; jump->pop; pushbyte 2; pop; returnvoid
    assert_unchanged(vec![0x24, 1, 0x10, 2, 0, 0, 0x24, 2, 0x29, 0x47], vec![]);
    // Exception range starts at the pop (coverage differs across pair):
    // try{pop; pushbyte 2; throw} handler{newcatch 0; pop; returnvoid}
    assert_unchanged(
        vec![0x24, 1, 0x29, 0x24, 2, 0x03, 0x5a, 0, 0x29, 0x47],
        vec![exc(2, 6, 6)],
    );
}

#[test]
fn handler_target_producer_never_fires() {
    // try{pushbyte 1; throw} handler{pushbyte 2; pop; returnvoid}
    assert_unchanged(vec![0x24, 1, 0x03, 0x24, 2, 0x29, 0x47], vec![exc(0, 3, 3)]);
}

#[test]
fn exact_pair_exception_range_declined_other_pair_fires() {
    // pushbyte 9; pop; try{pushbyte 1; pop} pushundefined; returnvalue
    // handler{newcatch 0; pop; pushundefined; returnvalue}
    let mut b = body(vec![
        0x24, 9, 0x29, 0x24, 1, 0x29, 0x21, 0x48, 0x5a, 0, 0x29, 0x21, 0x48,
    ]);
    b.exceptions = vec![exc(3, 6, 8)];
    let ir = decode(&b);
    let out = remove_pure_pops(&pool(), &ir).expect("pass");
    assert!(
        out.changed,
        "first pair must still fire (pair-level decline)"
    );
    assert_eq!(
        ops(&out.ir),
        vec![0x24, 0x29, 0x21, 0x48, 0x5a, 0x29, 0x21, 0x48]
    );
    assert_eq!(out.ir.exceptions.len(), 1);
    assert_eq!(out.ir.exceptions[0].handler_instr(), Some(4));
    assert!(!emit_code(TYPED, &out.ir).is_empty());
}

#[test]
fn unreachable_pure_pair_left_for_dead_code() {
    assert_unchanged(vec![0x47, 0x24, 1, 0x29, 0x47], vec![]);
}

#[test]
fn broken_ir_is_rejected_before_pure_pop() {
    let mut ir = decode(&body(vec![0x24, 1, 0x29, 0x47]));
    ir.blocks[0]
        .successors
        .push(ash_abc_core::optimizer::ir::Edge {
            to_block: 7,
            kind: ash_abc_core::optimizer::ir::EdgeKind::Branch,
        });
    assert!(matches!(
        remove_pure_pops(&pool(), &ir),
        Err(IrError::InvalidIr(_))
    ));
}

#[test]
fn selection_parses_pure_pop_but_all_excludes_it() {
    let sel = PassSelection::from_names(&["pure-pop"]).expect("parses");
    assert!(sel.contains(OptimizePass::PurePop));
    assert_eq!(sel.names(), vec!["pure-pop"]);
    assert!(
        !PassSelection::ALL.contains(OptimizePass::PurePop),
        "ALL must stay the stage 3 set"
    );
    assert_eq!(
        PassSelection::ALL.names(),
        vec!["nop-removal", "jump-simplification", "dead-code"]
    );
    assert_eq!(
        OptimizePass::parse("pure-pop").expect("parse"),
        OptimizePass::PurePop
    );
    let err = OptimizePass::parse("bogus").expect_err("unknown");
    assert!(err.to_string().contains("pure-pop"), "{err}");
}

/// Minimal whole-file builder (mirrors the `optimizer_stage4` harness).
fn file_bytes(code: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u16(16);
    w.write_u16(46);
    pool().encode(&mut w);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u8(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(1);
    w.write_u30(0);
    w.write_u30(9);
    w.write_u30(9);
    w.write_u30(0);
    w.write_u30(0);
    w.write_u30(u32::try_from(code.len()).unwrap_or(u32::MAX));
    w.write_bytes(code);
    w.write_u30(0);
    w.write_u30(0);
    w.into_inner()
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one whole-file scenario: default exclusion, explicit run, parallel agreement, idempotence"
)]
fn whole_file_pure_pop_only_applies_reports_and_is_idempotent() {
    // pushint 1; pop; getlocal0; pop; returnvoid
    let file = file_bytes(&[0x2d, 1, 0x29, 0xd0, 0x29, 0x47]);
    // Default ALL must not fire it (explicit-only rollout).
    let (bytes, report) = OptimizeConfig::new(true)
        .optimize_reported(&file)
        .expect("default");
    assert_eq!(report.outcome, OptimizeOutcome::RanUnchanged);
    assert_eq!(bytes, file);
    assert_eq!(report.pure_pops_removed, 0);
    // Explicit selection fires, verifies, reports truthfully.
    let cfg = OptimizeConfig::only(OptimizePass::PurePop);
    let (on, report) = cfg.optimize_reported(&file).expect("pure-pop only");
    assert_eq!(report.outcome, OptimizeOutcome::Applied, "{report:?}");
    assert_eq!(report.pure_pops_removed, 2);
    assert_eq!(report.dead_removed, 0);
    assert_eq!(report.applied_pass_names(), &["pure-pop"]);
    assert_eq!(report.selected_passes, vec!["pure-pop"]);
    assert!(report.executed_passes.contains(&"pure-pop"));
    let verified = verify_abc(&on).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
    assert!(on.len() < file.len(), "output should shrink");
    // Parallel jobs path agrees byte-for-byte with serial.
    let mut parallel = OptimizeConfig::only(OptimizePass::PurePop);
    parallel.jobs = 8;
    let (on_par, report_par) = parallel.optimize_reported(&file).expect("parallel");
    assert_eq!(on_par, on);
    assert_eq!(report_par.pure_pops_removed, report.pure_pops_removed);
    // Plain form agrees; second run is a byte-stable no-op.
    assert_eq!(cfg.optimize(&file).expect("plain"), on);
    let (twice, report2) = cfg.optimize_reported(&on).expect("second run");
    assert_eq!(twice, on);
    assert_eq!(report2.outcome, OptimizeOutcome::RanUnchanged);
    assert_eq!(report2.pure_pops_removed, 0);
}
