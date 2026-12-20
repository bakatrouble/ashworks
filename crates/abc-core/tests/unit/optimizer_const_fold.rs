//! Const-fold tests: provable literal int folds fire and verify;
//! overflow / signed-zero / coercing / dynamic / cross-block /
//! handler / coverage / unreachable shapes never fire.

use ash_abc_core::optimizer::const_fold::fold_constants;
use ash_abc_core::verify::ExceptionEntry;

use super::optimizer_const_harness::{
    TYPED, body_code, code_of, decode, emit_code, exc, ops, pb, pool, pshort,
};
use ash_abc_core::optimizer::ir::IrError;

type FoldCase = (Vec<u8>, Vec<u8>, u8, u8, Vec<u32>);

fn assert_fold(code: Vec<u8>, expected_op: u8, expected_operands: &[u32], simplified: u32) {
    let ir = decode(&body_code(code));
    let out = fold_constants(&pool(), &ir).expect("fold");
    assert!(out.changed, "fold must fire");
    assert_eq!(out.simplified, simplified);
    assert_eq!(out.ir.instrs[0].op, expected_op);
    assert_eq!(out.ir.instrs[0].operands, expected_operands);
    assert_eq!(out.ir.instrs[1].op, 0x48, "returnvalue survives");
    assert_eq!(out.ir.instrs.len(), 2);
    assert!(!emit_code(TYPED, &out.ir).is_empty());
}
fn assert_fold_unchanged(code: Vec<u8>, exceptions: Vec<ExceptionEntry>) {
    let mut b = body_code(code);
    b.exceptions = exceptions;
    let ir = decode(&b);
    let before = ops(&ir);
    let out = fold_constants(&pool(), &ir).expect("fold");
    assert!(!out.changed, "must not fold ops {before:x?}");
    assert_eq!(ops(&out.ir), before);
}

#[test]
fn binary_int_folds_fire_and_verify() {
    // (a bytes, b bytes, opcode, result op, result operands)
    let cases: Vec<FoldCase> = vec![
        (pb(20), pb(22), 0xc5, 0x24, vec![42]),             // add_i
        (pb(100), pb(100), 0xa0, 0x25, vec![200]),          // add -> pushshort
        (pb(5), pb(9), 0xc6, 0x24, vec![252]),              // subtract_i -4
        (pb(6), pb(7), 0xc7, 0x24, vec![42]),               // multiply_i
        (pb(6), pb(7), 0xa2, 0x24, vec![42]),               // multiply
        (pb(84), pb(2), 0xa3, 0x24, vec![42]),              // divide exact
        (pb(17), pb(5), 0xa4, 0x24, vec![2]),               // modulo
        (pb(-5), pb(3), 0xa4, 0x24, vec![254]),             // modulo -2
        (pb(12), pb(10), 0xa8, 0x24, vec![8]),              // bitand
        (pb(12), pb(10), 0xa9, 0x24, vec![14]),             // bitor
        (pb(12), pb(10), 0xaa, 0x24, vec![6]),              // bitxor
        (pb(1), pb(5), 0xa5, 0x24, vec![32]),               // lshift
        (pb(-16), pb(2), 0xa6, 0x24, vec![252]),            // rshift -4
        (pb(8), pb(1), 0xa7, 0x24, vec![4]),                // urshift
        (vec![0x2d, 1], vec![0x2d, 1], 0xab, 0x26, vec![]), // equals 42==42
        (pb(3), pb(4), 0xad, 0x26, vec![]),                 // less_than
        (pb(3), pb(4), 0xb0, 0x27, vec![]),                 // greaterequals false
        (pshort(300), pb(1), 0xc5, 0x25, vec![301]),        // add_i via pushshort
        (pb(-5), pb(-5), 0xac, 0x26, vec![]),               // strictequals
        (pb(9), pb(3), 0xae, 0x27, vec![]),                 // lessequals false
    ];
    for (a, b, op, exp_op, exp_ops) in cases {
        assert_fold(code_of(&[&a, &b, &[op]], 0x48), exp_op, &exp_ops, 1);
    }
    // Exact emitted bytes for the pushshort result.
    let ir = decode(&body_code(code_of(&[&pb(100), &pb(100), &[0xa0]], 0x48)));
    let out = fold_constants(&pool(), &ir).expect("fold");
    assert_eq!(emit_code(TYPED, &out.ir), vec![0x25, 0xc8, 0x01, 0x48]);
}

#[test]
fn unary_int_folds_fire_and_verify() {
    let cases: Vec<(Vec<u8>, u8, u8, Vec<u32>)> = vec![
        (pb(5), 0xc4, 0x24, vec![251]), // negate_i
        (pb(5), 0x90, 0x24, vec![251]), // negate
        (pb(0), 0x96, 0x26, vec![]),    // not -> true
        (pb(7), 0x96, 0x27, vec![]),    // not -> false
        (pb(0), 0x97, 0x24, vec![255]), // bitnot -1
    ];
    for (a, op, exp_op, exp_ops) in cases {
        assert_fold(code_of(&[&a, &[op]], 0x48), exp_op, &exp_ops, 1);
    }
}

#[test]
fn fold_chain_collapses_to_fixpoint() {
    // ((1 + 2) + 3): two folds over sweeps.
    let code = code_of(&[&pb(1), &pb(2), &[0xc5], &pb(3), &[0xc5]], 0x48);
    assert_fold(code, 0x24, &[6], 2);
}

#[test]
fn unprovable_folds_never_fire() {
    let unchanged: Vec<Vec<u8>> = vec![
        code_of(&[&[0x2d, 2], &pb(1), &[0xc5]], 0x48), // add_i overflow MAX+1
        code_of(&[&[0x2d, 2], &pb(1), &[0xa0]], 0x48), // add overflow
        code_of(&[&[0x2d, 2], &pb(2), &[0xa2]], 0x48), // multiply overflow
        code_of(&[&pb(7), &pb(2), &[0xa3]], 0x48),     // divide inexact
        code_of(&[&pb(1), &pb(0), &[0xa3]], 0x48),     // divide by zero
        code_of(&[&pb(0), &pb(5), &[0xa3]], 0x48),     // divide 0 dividend (-0)
        code_of(&[&pb(5), &pb(0), &[0xa4]], 0x48),     // modulo by zero
        code_of(&[&pb(-5), &pb(5), &[0xa4]], 0x48),    // modulo -0 result
        code_of(&[&[0x2d, 3], &pb(-1), &[0xa4]], 0x48), // modulo MIN % -1
        code_of(&[&pb(0), &[0x90]], 0x48),             // negate 0 (-0)
        code_of(&[&[0x2d, 3], &[0x90]], 0x48),         // negate MIN (2^31 double)
        code_of(&[&[0x2d, 3], &[0xc4]], 0x48),         // negate_i MIN
        code_of(&[&[0x2d, 4], &pb(0), &[0xa7]], 0x48), // urshift -1 >>> 0 (uint)
        code_of(&[&[0xd0], &pb(1), &[0xc5]], 0x48),    // getlocal operand
        code_of(&[&[0x2f, 1], &pb(1), &[0xa0]], 0x48), // pushdouble operand
        code_of(&[&[0x2e, 1], &pb(1), &[0xc5]], 0x48), // pushuint operand
        code_of(&[&[0x2c, 2], &pb(1), &[0xa0]], 0x48), // pushstring add (concat)
        code_of(&[&pb(1), &pb(2), &[0x73], &[0xc5]], 0x48), // convert_i between
        code_of(&[&pb(1), &[0xf0, 7], &pb(2), &[0xc5]], 0x48), // debugline between pushes
        vec![0x24, 1, 0x10, 0, 0, 0, 0x24, 2, 0xc5, 0x48], // cross-block pattern
        vec![0x47, 0x24, 1, 0x24, 2, 0xc5, 0x48],      // unreachable pattern
    ];
    for code in unchanged {
        assert_fold_unchanged(code, vec![]);
    }
}

#[test]
fn fold_declines_handler_target_and_coverage_boundary() {
    // Handler starts at the producer: try{push9; throw}
    // handler{push1; push2; add_i; returnvalue}
    assert_fold_unchanged(
        vec![0x24, 9, 0x03, 0x24, 1, 0x24, 2, 0xc5, 0x48],
        vec![exc(0, 3, 3)],
    );
    // Exception range starts at the second push (coverage differs
    // across the pattern).
    assert_fold_unchanged(
        vec![0x24, 1, 0x24, 2, 0xc5, 0x03, 0x5a, 0, 0x29, 0x21, 0x48],
        vec![exc(2, 6, 6)],
    );
}

#[test]
fn broken_ir_is_rejected_before_const_fold() {
    let mut ir = decode(&body_code(vec![0x24, 1, 0x24, 2, 0xc5, 0x48]));
    ir.blocks[0]
        .successors
        .push(ash_abc_core::optimizer::ir::Edge {
            to_block: 7,
            kind: ash_abc_core::optimizer::ir::EdgeKind::Branch,
        });
    assert!(matches!(
        fold_constants(&pool(), &ir),
        Err(IrError::InvalidIr(_))
    ));
}
