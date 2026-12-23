//! Scope-stack and operand-domain checks (round 3): scope balance vs
//! `max_scope`, `newcatch` exception-index domain, type-operand
//! multiname kinds, nonzero scope-search multinames.

use ash_abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use ash_abc_core::verify::{ExceptionEntry, MethodBody, MethodInfo, VerifyError, verify_method};

/// strings: 1="void", 2="x", 3="y"; namespaces: 1=public;
/// multinames: 1=QName(public,"void"), 2=QName(public,"x"),
/// 3=QName(public,"y"), 4=RTQName("x") (runtime-name form).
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

fn body(code: Vec<u8>, max_stack: u32, max_regs: u32, max_scope: u32) -> MethodBody {
    MethodBody {
        method: 0,
        max_stack,
        max_registers: max_regs,
        scope_depth: 0,
        max_scope,
        code,
        exceptions: Vec::new(),
    }
}

fn check(b: &MethodBody) -> Result<ash_abc_core::VerifyReport, VerifyError> {
    verify_method(&pool(), &VOID, b, 4, 2)
}

#[test]
fn scope_push_pop_balanced() {
    // pushnull; pushscope; popscope; returnvoid (peak scope 1 <= 1+slack)
    let b = body(vec![0x20, 0x30, 0x1d, 0x47], 1, 1, 1);
    check(&b).expect("balanced scope push/pop");
    // Nested pushes within the declared bound plus slack pass.
    let b = body(vec![0x20, 0x30, 0x20, 0x30, 0x1d, 0x1d, 0x47], 1, 1, 1);
    check(&b).expect("peak 2 within max_scope 1 + slack");
}

#[test]
fn scope_underflow_at_popscope() {
    let b = body(vec![0x1d, 0x47], 0, 1, 1);
    assert!(matches!(
        check(&b),
        Err(VerifyError::ScopeUnderflow { opcode: 0x1d, .. })
    ));
}

#[test]
fn scope_overflow_past_header_plus_slack() {
    // Three pushes (peak 3) against max_scope 1 (limit 2): overflow.
    let b = body(
        vec![0x20, 0x30, 0x20, 0x30, 0x20, 0x30, 0x29, 0x29, 0x29, 0x47],
        3,
        1,
        1,
    );
    assert!(matches!(
        check(&b),
        Err(VerifyError::ScopeOverflow { max_scope: 1, .. })
    ));
}

#[test]
fn scope_join_merges_to_shallower() {
    // pushtrue; iffalse L; pushnull; pushscope; L: popscope; returnvoid
    // Branch reaches L at scope 0, fallthrough at scope 1; min-merge
    // leaves 0 at the popscope: underflow.
    // pcs: 0 pushtrue, 1 iffalse(1..4), 5 pushnull, 6 pushscope,
    //      7 popscope, 8 returnvoid; iffalse disp = 7-5 = 2.
    let b = body(vec![0x26, 0x12, 2, 0, 0, 0x20, 0x30, 0x1d, 0x47], 2, 1, 3);
    assert!(matches!(
        check(&b),
        Err(VerifyError::ScopeUnderflow { pc: 7, .. })
    ));
}

#[test]
fn newcatch_pushes_one_scope() {
    // try: pushnull; throw handler: newcatch 0; popscope; pop; pop; returnvoid
    // Handler entry (operand 1, scope 0): newcatch -> (2, 1),
    // popscope -> (2, 0), pop x2 -> (0, 0).
    let mut b = body(vec![0x20, 0x03, 0x5a, 0, 0x1d, 0x29, 0x29, 0x47], 2, 1, 1);
    b.exceptions = vec![ExceptionEntry {
        from: 0,
        to: 2,
        target: 2,
        type_name: 2,
        name: 0,
    }];
    check(&b).expect("newcatch scope balanced by popscope");
}

#[test]
fn newcatch_index_domain() {
    // Operand 5 with a single exception entry: exception-table domain.
    let mut b = body(vec![0x20, 0x03, 0x5a, 5, 0x47], 2, 1, 1);
    b.exceptions = vec![ExceptionEntry {
        from: 0,
        to: 2,
        target: 2,
        type_name: 2,
        name: 0,
    }];
    assert!(matches!(
        check(&b),
        Err(VerifyError::ExceptionIndexOutOfBounds {
            index: 5,
            count: 1,
            ..
        })
    ));
}

#[test]
fn type_operand_kind_domain() {
    // astype with a runtime-name multiname (4 = RTQName) is rejected.
    let b = body(vec![0x20, 0x86, 4, 0x29, 0x47], 1, 1, 1);
    assert!(matches!(
        check(&b),
        Err(VerifyError::MultinameKindMismatch {
            index: 4,
            kind: "RTQName",
            ..
        })
    ));
    // coerce/istype share the domain; QName form passes.
    let b = body(vec![0x20, 0x80, 4, 0x29, 0x47], 1, 1, 1);
    assert!(matches!(
        check(&b),
        Err(VerifyError::MultinameKindMismatch { opcode: 0x80, .. })
    ));
    let b = body(vec![0x20, 0x86, 2, 0x29, 0x47], 1, 1, 1);
    check(&b).expect("astype with QName type operand");
}

#[test]
fn scope_search_needs_nonzero_multiname() {
    // getlex 0 / findpropstrict 0: index 0 is not a usable multiname.
    let b = body(vec![0x60, 0, 0x29, 0x47], 1, 1, 1);
    assert!(matches!(
        check(&b),
        Err(VerifyError::PoolIndexOutOfBounds {
            index: 0,
            kind: "multiname",
            ..
        })
    ));
    let b = body(vec![0x5d, 0, 0x29, 0x47], 1, 1, 1);
    assert!(matches!(
        check(&b),
        Err(VerifyError::PoolIndexOutOfBounds { opcode: 0x5d, .. })
    ));
    // getproperty 0 (wildcard shape) stays allowed.
    let b = body(vec![0xd0, 0x66, 0, 0x29, 0x47], 1, 1, 1);
    check(&b).expect("getproperty wildcard index 0 allowed");
}
