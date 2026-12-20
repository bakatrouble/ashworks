//! Const-branch tests (truthiness pairs, comparison triples,
//! declines) plus driver composition and whole-file reporting for
//! both const passes.

use ash_abc_core::optimizer::const_branch::simplify_const_branches;
use ash_abc_core::optimizer::ir::{IrError, TargetRef};
use ash_abc_core::optimizer::passes::optimize_method_with;
use ash_abc_core::verify::{ExceptionEntry, verify_abc};
use ash_abc_core::{OptimizeConfig, OptimizeOutcome, OptimizePass, PassSelection};

use super::optimizer_const_harness::{
    TYPED, VOID, body_code, decode, emit_code, exc, file_bytes, ops, pb, pool, pshort,
};

fn assert_pair(producer: &[u8], branch_op: u8, taken: bool) {
    let mut code = producer.to_vec();
    code.extend_from_slice(&[branch_op, 0, 0, 0, 0x21, 0x48]);
    let ir = decode(&body_code(code));
    let out = simplify_const_branches(&pool(), &ir).expect("branch pass");
    assert!(out.changed, "pair must simplify (op {branch_op:#x})");
    assert_eq!(out.simplified, 1);
    let expected: Vec<u8> = if taken {
        vec![0x02, 0x10, 0x21, 0x48]
    } else {
        vec![0x02, 0x02, 0x21, 0x48]
    };
    assert_eq!(ops(&out.ir), expected);
    if taken {
        assert_eq!(out.ir.instrs[1].branch, Some(TargetRef::Instr(2)));
    }
    assert!(!emit_code(TYPED, &out.ir).is_empty());
}

#[test]
fn literal_truthiness_pairs_fire_and_verify() {
    // (producer bytes, branch op, taken) - iftrue=0x11, iffalse=0x12
    let cases: Vec<(Vec<u8>, u8, bool)> = vec![
        (vec![0x26], 0x12, false), // pushtrue / iffalse
        (vec![0x26], 0x11, true),
        (vec![0x27], 0x11, false), // pushfalse
        (vec![0x20], 0x11, false), // pushnull
        (vec![0x21], 0x12, true),  // pushundefined / iffalse
        (vec![0x28], 0x11, false), // pushnan is falsey
        (vec![0x28], 0x12, true),
        (pb(0), 0x11, false),
        (pb(0), 0x12, true),
        (pb(-128), 0x11, true),
        (pshort(0), 0x11, false),
        (pshort(-3), 0x11, true),
        (vec![0x2d, 1], 0x11, true),  // pushint 42
        (vec![0x2d, 0], 0x11, false), // pushint 0 (dummy slot)
        (vec![0x2e, 1], 0x11, true),  // pushuint 7
        (vec![0x2f, 1], 0x11, true),  // pushdouble 1.5
        (vec![0x2f, 3], 0x11, false), // pushdouble -0.0
        (vec![0x2f, 2], 0x11, false), // pushdouble NaN
        (vec![0x2c, 0], 0x11, false), // pushstring ""
        (vec![0x2c, 2], 0x11, true),  // pushstring "x"
        (vec![0x31, 1], 0x12, false), // pushnamespace always truthy
    ];
    for (producer, op, taken) in cases {
        assert_pair(&producer, op, taken);
    }
}

fn assert_triple(a: &[u8], b: &[u8], op: u8, taken: bool) {
    let mut code = a.to_vec();
    code.extend_from_slice(b);
    code.extend_from_slice(&[op, 0, 0, 0, 0x21, 0x48]);
    let ir = decode(&body_code(code));
    let out = simplify_const_branches(&pool(), &ir).expect("branch pass");
    assert!(out.changed, "triple must simplify (op {op:#x})");
    assert_eq!(out.simplified, 1);
    let expected: Vec<u8> = if taken {
        vec![0x02, 0x02, 0x10, 0x21, 0x48]
    } else {
        vec![0x02, 0x02, 0x02, 0x21, 0x48]
    };
    assert_eq!(ops(&out.ir), expected);
    if taken {
        assert_eq!(out.ir.instrs[2].branch, Some(TargetRef::Instr(3)));
    }
    assert!(!emit_code(TYPED, &out.ir).is_empty());
}

#[test]
fn comparison_branch_triples_fire_and_verify() {
    // (a, b, branch op, taken) - operand order: a pushed first.
    let cases: Vec<(i8, i8, u8, bool)> = vec![
        (1, 2, 0x0c, false), // ifnlt: !(1<2)
        (2, 1, 0x0c, true),  // ifnlt: !(2<1)
        (1, 2, 0x15, true),  // iflt
        (2, 1, 0x15, false),
        (4, 4, 0x13, true), // ifeq
        (4, 5, 0x13, false),
        (4, 4, 0x1a, false), // ifstrictne
        (5, 9, 0x18, false), // ifge
        (5, 9, 0x0f, true),  // ifnge: !(5>=9)
        (9, 5, 0x0d, true),  // ifnle: !(9<=5)
        (5, 9, 0x0e, true),  // ifngt: !(5>9)
        (9, 5, 0x17, true),  // ifgt
        (5, 9, 0x16, true),  // ifle
    ];
    for (a, b, op, taken) in cases {
        assert_triple(&pb(a), &pb(b), op, taken);
    }
}

fn assert_branch_unchanged(code: Vec<u8>, exceptions: Vec<ExceptionEntry>) {
    let mut b = body_code(code);
    b.exceptions = exceptions;
    let ir = decode(&b);
    let before = ops(&ir);
    let out = simplify_const_branches(&pool(), &ir).expect("branch pass");
    assert!(!out.changed, "must not simplify ops {before:x?}");
    assert_eq!(ops(&out.ir), before);
}

#[test]
fn unprovable_branches_never_fire() {
    let unchanged: Vec<Vec<u8>> = vec![
        vec![0xd0, 0x11, 0, 0, 0, 0x21, 0x48], // getlocal0 / iftrue
        // debug between push and branch breaks adjacency
        vec![0x24, 1, 0xef, 0, 2, 0, 7, 0x11, 0, 0, 0, 0x21, 0x48],
        // push in one block, iftrue starts the next
        vec![0x24, 1, 0x10, 0, 0, 0, 0x11, 0, 0, 0, 0x21, 0x48],
        // unreachable pair branching to code end
        vec![0x47, 0x26, 0x11, 0, 0, 0],
        // getlocal comparison triple: [getlocal0, pushbyte0, ifngt]
        vec![0xd0, 0x24, 0, 0x0e, 0, 0, 0, 0x21, 0x48],
    ];
    for code in unchanged {
        assert_branch_unchanged(code, vec![]);
    }
    // Handler starts at the producer push.
    assert_branch_unchanged(
        vec![0x24, 9, 0x03, 0x26, 0x11, 0, 0, 0, 0x21, 0x48],
        vec![exc(0, 3, 3)],
    );
    // Exception range starts at the branch (branch is a leader,
    // so the pair spans blocks).
    assert_branch_unchanged(vec![0x24, 1, 0x11, 0, 0, 0, 0x21, 0x48], vec![exc(2, 6, 7)]);
}

#[test]
fn broken_ir_is_rejected_before_const_branch() {
    let mut ir = decode(&body_code(vec![0x26, 0x11, 0, 0, 0, 0x21, 0x48]));
    ir.blocks[0]
        .successors
        .push(ash_abc_core::optimizer::ir::Edge {
            to_block: 7,
            kind: ash_abc_core::optimizer::ir::EdgeKind::Branch,
        });
    assert!(matches!(
        simplify_const_branches(&pool(), &ir),
        Err(IrError::InvalidIr(_))
    ));
}

#[test]
fn selection_parses_const_passes_but_all_excludes_them() {
    let sel = PassSelection::from_names(&["const-fold", "const-branch"]).expect("parses");
    assert!(sel.contains(OptimizePass::ConstFold));
    assert!(sel.contains(OptimizePass::ConstBranch));
    assert_eq!(sel.names(), vec!["const-fold", "const-branch"]);
    assert!(
        !PassSelection::ALL.contains(OptimizePass::ConstFold)
            && !PassSelection::ALL.contains(OptimizePass::ConstBranch),
        "ALL must stay the stage 3 set"
    );
    let err = OptimizePass::parse("bogus").expect_err("unknown");
    assert!(err.to_string().contains("const-fold"), "{err}");
}

#[test]
fn driver_composes_fold_branch_nop() {
    // pushbyte1; pushbyte2; ifnlt->pushundef; pushundef; returnvalue
    // 1<2 so ifnlt not taken -> nops -> nop removal cleans up.
    let ir = decode(&body_code(vec![
        0x24, 1, 0x24, 2, 0x0c, 0, 0, 0, 0x21, 0x48,
    ]));
    let sel = PassSelection::only(OptimizePass::ConstBranch)
        .with(OptimizePass::NopRemoval)
        .with(OptimizePass::DeadCode);
    let (out_ir, stats) = optimize_method_with(&pool(), &ir, sel).expect("driver");
    assert_eq!(stats.const_branches, 1);
    assert_eq!(stats.nops_removed, 3);
    assert_eq!(ops(&out_ir), vec![0x21, 0x48]);
    assert!(!emit_code(TYPED, &out_ir).is_empty());

    // pushbyte1; pushbyte2; add_i; iftrue->pushundef; pushundef; ret
    // fold makes pushbyte3, whose truthiness simplifies the branch.
    let ir = decode(&body_code(vec![
        0x24, 1, 0x24, 2, 0xc5, 0x11, 0, 0, 0, 0x21, 0x48,
    ]));
    let sel = PassSelection::only(OptimizePass::ConstFold)
        .with(OptimizePass::ConstBranch)
        .with(OptimizePass::NopRemoval);
    let (out_ir, stats) = optimize_method_with(&pool(), &ir, sel).expect("driver");
    assert_eq!(stats.const_folds, 1);
    assert_eq!(stats.const_branches, 1);
    assert_eq!(ops(&out_ir), vec![0x10, 0x21, 0x48]);
    assert_eq!(out_ir.instrs[0].branch, Some(TargetRef::Instr(1)));
    assert!(!emit_code(TYPED, &out_ir).is_empty());
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one whole-file scenario per pass: default exclusion, explicit run, idempotence"
)]
fn whole_file_const_passes_apply_report_and_are_idempotent() {
    // const-fold only: pushbyte20; pushbyte22; add_i; pop; returnvoid
    let file = file_bytes(&[0x24, 20, 0x24, 22, 0xc5, 0x29, 0x47]);
    let (bytes, report) = OptimizeConfig::new(true)
        .optimize_reported(&file)
        .expect("default");
    assert_eq!(report.outcome, OptimizeOutcome::RanUnchanged);
    assert_eq!(bytes, file, "ALL must not imply const-fold");
    assert_eq!(report.const_folds, 0);

    let cfg = OptimizeConfig::only(OptimizePass::ConstFold);
    let (on, report) = cfg.optimize_reported(&file).expect("fold only");
    assert_eq!(report.outcome, OptimizeOutcome::Applied, "{report:?}");
    assert_eq!(report.const_folds, 1);
    assert_eq!(report.applied_pass_names(), vec!["const-fold"]);
    let verified = verify_abc(&on).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
    assert_eq!(cfg.optimize(&file).expect("plain"), on);
    let (twice, report2) = cfg.optimize_reported(&on).expect("second run");
    assert_eq!(twice, on);
    assert_eq!(report2.outcome, OptimizeOutcome::RanUnchanged);
    assert_eq!(report2.const_folds, 0);

    // const-branch only: pushtrue; iffalse->returnvoid; returnvoid
    let file = file_bytes(&[0x26, 0x12, 0, 0, 0, 0x47]);
    assert_eq!(VOID.return_type, 1);
    let cfg = OptimizeConfig::only(OptimizePass::ConstBranch);
    let (on, report) = cfg.optimize_reported(&file).expect("branch only");
    assert_eq!(report.outcome, OptimizeOutcome::Applied, "{report:?}");
    assert_eq!(report.const_branches, 1);
    assert_eq!(report.applied_pass_names(), vec!["const-branch"]);
    let verified = verify_abc(&on).expect("decodes");
    assert!(verified.is_ok(), "failures: {:?}", verified.failures);
    let (twice, report2) = cfg.optimize_reported(&on).expect("second run");
    assert_eq!(twice, on);
    assert_eq!(report2.const_branches, 0);
}
