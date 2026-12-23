//! Optimizer IR lookupswitch tests (split from
//! `optimizer_ir` for the layout cap; fixtures in
//! `optimizer_ir`).

use ash_abc_core::optimizer::ir::{IrError, TargetRef};

use super::optimizer_ir::{TYPED, body, decode, round_trip};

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
