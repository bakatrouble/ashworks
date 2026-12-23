//! AVM2 verifier tests: hand-built bodies over a fixed pool, plus whole-file fixtures.

use ash_abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use ash_abc_core::reader::Writer;
use ash_abc_core::verify::{
    ExceptionEntry, MethodBody, MethodInfo, VerifyError, verify_abc, verify_method,
};

/// strings: 1="void", 2="x", 3="y"; namespaces: 1=public;
/// multinames: 1=QName(public,"void"), 2=QName(public,"x"), 3=QName(public,"y"), 4=RTQName("x") (late).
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
const UNDECLARED: MethodInfo = MethodInfo {
    return_type: 0,
    param_count: 0,
};

fn body(code: Vec<u8>, max_stack: u32, max_regs: u32) -> MethodBody {
    MethodBody {
        method: 0,
        max_stack,
        max_registers: max_regs,
        scope_depth: 0,
        max_scope: 0,
        code,
        exceptions: Vec::new(),
    }
}

fn check(method: MethodInfo, b: &MethodBody) -> Result<ash_abc_core::VerifyReport, VerifyError> {
    verify_method(&pool(), &method, b, 4, 2)
}

#[test]
fn good_straightline() {
    let b = body(vec![0x24, 1, 0x63, 0, 0x24, 2, 0x48], 1, 2);
    let r = check(TYPED, &b).expect("typed returnvalue body");
    assert_eq!(r.bodies_checked, 1);
    assert_eq!(r.instructions_checked, 4);
    assert_eq!(r.max_stack_seen, 1);
}

#[test]
fn good_join_same_depth() {
    // pushtrue; iffalse L; pushbyte 2; pop; L: pushundefined; returnvalue
    let b = body(vec![0x26, 0x12, 3, 0, 0, 0x24, 2, 0x29, 0x21, 0x48], 1, 1);
    check(TYPED, &b).expect("join with equal depths");
}

#[test]
fn good_loop_back_edge() {
    // L: pushbyte 1; iffalse END; jump L; END: pushundefined; returnvalue
    // pcs: 0 label, 1 pushbyte, 3 iffalse, 7 jump, 11 pushundefined, 12 returnvalue
    let b = body(
        vec![
            0x09, 0x24, 1, 0x12, 4, 0, 0, 0x10, //
            0xf5, 0xff, 0xff, 0x21, 0x48,
        ],
        1,
        1,
    );
    check(TYPED, &b).expect("loop back-edge");
}

#[test]
fn good_lookupswitch_stacked_cases() {
    // pushbyte 0; lookupswitch def->END cases=[END, END]; END: pushundefined; returnvalue
    // switch pc=2, END=13: displacements 11, 11, 11 (duplicates tolerated)
    let b = body(
        vec![0x24, 0, 0x1b, 11, 0, 0, 1, 11, 0, 0, 11, 0, 0, 0x21, 0x48],
        1,
        1,
    );
    check(TYPED, &b).expect("lookupswitch with stacked cases");
}

#[test]
fn good_catch_handler() {
    // try: pushbyte 1; throw handler: newcatch 0 (exception index); pop; returnvoid
    let mut b = body(vec![0x24, 1, 0x03, 0x5a, 0, 0x29, 0x47], 2, 1);
    b.exceptions = vec![ExceptionEntry {
        from: 0,
        to: 3,
        target: 3,
        type_name: 2,
        name: 0,
    }];
    check(VOID, &b).expect("catch handler seeded with exception");
}

#[test]
fn good_late_getproperty_pops_name() {
    // getlocal0; pushbyte 9; getproperty RTQName; returnvalue (2->1 pop)
    let b = body(vec![0xd0, 0x24, 9, 0x66, 4, 0x48], 2, 1);
    check(TYPED, &b).expect("late getproperty");
    // Static form is 1->1: getlocal0; getproperty x; returnvalue.
    let b = body(vec![0xd0, 0x66, 2, 0x48], 1, 1);
    check(TYPED, &b).expect("static getproperty");
}

#[test]
fn undeclared_return_either_kind_ok() {
    check(UNDECLARED, &body(vec![0x47], 0, 1)).expect("undeclared returnvoid");
    check(UNDECLARED, &body(vec![0x21, 0x48], 1, 1)).expect("undeclared returnvalue");
}

#[test]
fn fails_pool_bounds() {
    for (code, kind) in [
        (vec![0x2c, 99, 0x47], "string"),
        (vec![0x2d, 99, 0x47], "int"),
        (vec![0x66, 99, 0x47], "multiname"),
        (vec![0x31, 99, 0x47], "namespace"),
    ] {
        match check(VOID, &body(code, 1, 1)) {
            Err(VerifyError::PoolIndexOutOfBounds {
                kind: k, index: 99, ..
            }) => {
                assert_eq!(k, kind);
            }
            other => panic!("expected pool bounds for {kind}, got {other:?}"),
        }
    }
}

#[test]
fn fails_local_bounds() {
    match check(VOID, &body(vec![0x62, 5, 0x47], 1, 2)) {
        Err(VerifyError::LocalIndexOutOfBounds { index: 5, .. }) => {}
        other => panic!("expected local bounds, got {other:?}"),
    }
    // Implicit form: setlocal3 with only 2 registers needs a value first.
    match check(VOID, &body(vec![0x20, 0xd7, 0x47], 1, 2)) {
        Err(VerifyError::LocalIndexOutOfBounds { index: 3, .. }) => {}
        other => panic!("expected implicit local bounds, got {other:?}"),
    }
}

#[test]
fn fails_unknown_and_truncated() {
    assert!(matches!(
        check(VOID, &body(vec![0x00], 0, 1)),
        Err(VerifyError::UnknownOpcode { opcode: 0, .. })
    ));
    assert!(matches!(
        check(VOID, &body(vec![0x2c], 1, 1)),
        Err(VerifyError::TruncatedOperand { .. })
    ));
}

#[test]
fn fails_branch_misaligned() {
    // jump disp -2 from end pc=4 targets pc=2, inside the jump operand.
    let b = body(vec![0x10, 0xfe, 0xff, 0xff, 0x47], 0, 1);
    assert!(matches!(
        check(VOID, &b),
        Err(VerifyError::BranchTargetMisaligned { target: 2, .. })
    ));
}

#[test]
fn fails_lookupswitch_unsorted() {
    // cases displacements 11 then 0 (decreasing); both targets on bounds.
    let b = body(
        vec![0x24, 0, 0x1b, 11, 0, 0, 1, 11, 0, 0, 0, 0, 0, 0x21, 0x48],
        1,
        1,
    );
    assert!(matches!(
        check(TYPED, &b),
        Err(VerifyError::LookupSwitchUnsorted { .. })
    ));
}

#[test]
fn fails_exceptions() {
    let base = || body(vec![0x24, 1, 0x29, 0x47], 1, 1);
    let mut b = base();
    b.exceptions = vec![ExceptionEntry {
        from: 2,
        to: 2,
        target: 0,
        type_name: 0,
        name: 0,
    }];
    assert!(matches!(
        check(VOID, &b),
        Err(VerifyError::ExceptionRangeInvalid { .. })
    ));
    let mut b = base();
    b.exceptions = vec![ExceptionEntry {
        from: 1,
        to: 3,
        target: 3,
        type_name: 0,
        name: 0,
    }];
    assert!(matches!(
        check(VOID, &b),
        Err(VerifyError::ExceptionMisaligned { field: "from", .. })
    ));
    let mut b = base();
    b.exceptions = vec![ExceptionEntry {
        from: 0,
        to: 99,
        target: 0,
        type_name: 0,
        name: 0,
    }];
    assert!(matches!(
        check(VOID, &b),
        Err(VerifyError::ExceptionRangeInvalid { .. })
    ));
}

#[test]
fn fails_tables_and_owner() {
    let mut b = body(vec![0x47], 0, 1);
    b.method = 9;
    assert!(matches!(
        check(VOID, &b),
        Err(VerifyError::InvalidMethodIndex { method: 9, .. })
    ));
    assert!(matches!(
        check(VOID, &body(vec![0x40, 99, 0x47], 1, 1)),
        Err(VerifyError::MethodIndexOutOfBounds { index: 99, .. })
    ));
    assert!(matches!(
        check(VOID, &body(vec![0x58, 99, 0x47], 1, 1)),
        Err(VerifyError::ClassIndexOutOfBounds { index: 99, .. })
    ));
}

#[test]
fn fails_stack_flow() {
    assert!(matches!(
        check(VOID, &body(vec![0x29, 0x47], 1, 1)),
        Err(VerifyError::StackUnderflow {
            needed: 1,
            have: 0,
            ..
        })
    ));
    // Depth 3 exceeds max_stack 1 by more than the asc off-by-one slack.
    assert!(matches!(
        check(TYPED, &body(vec![0x24, 1, 0x24, 2, 0x24, 3, 0x48], 1, 1)),
        Err(VerifyError::StackOverflow { max_stack: 1, .. })
    ));
    // Join tolerance: branch arrives depth 0, fallthrough depth 1 — the
    // reference verifier merges to the shallower depth (no error), and
    // the merged depth still underflows a following pop.
    let b = body(vec![0x26, 0x12, 2, 0, 0, 0x24, 1, 0x09, 0x21, 0x48], 2, 1);
    check(TYPED, &b).expect("depth slack at join tolerated (min-merge)");
    let b = body(
        vec![0x26, 0x12, 2, 0, 0, 0x24, 1, 0x09, 0x29, 0x21, 0x48],
        2,
        1,
    );
    assert!(matches!(
        check(TYPED, &b),
        Err(VerifyError::StackUnderflow { .. })
    ));
    assert!(matches!(
        check(TYPED, &body(vec![0x24, 1], 1, 1)),
        Err(VerifyError::FallsOffEnd { .. })
    ));
}

#[test]
fn fails_return_kind() {
    assert!(matches!(
        check(TYPED, &body(vec![0x47], 0, 1)),
        Err(VerifyError::ReturnTypeMismatch {
            declared_void: false,
            ..
        })
    ));
    // Tolerated by the reference verifier (value coerced away): the
    // reference codegen emits `returnvalue` in `:void` methods.
    check(VOID, &body(vec![0x20, 0x48], 1, 1)).expect("returnvalue in :void tolerated");
}

/// Assemble a minimal ABC file: `methods` records returning `ret`,
/// the given `(method, code, max_stack)` bodies.
fn abc_bytes(bodies: &[(u32, Vec<u8>, u32)], methods: u32, ret: u32) -> Vec<u8> {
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
    w.write_u30(0); // metadata
    w.write_u30(0); // classes
    w.write_u30(0); // scripts
    w.write_u30(u32::try_from(bodies.len()).unwrap_or(u32::MAX));
    for (m, code, ms) in bodies {
        w.write_u30(*m);
        w.write_u30(*ms);
        w.write_u30(2);
        w.write_u30(0);
        w.write_u30(0);
        w.write_u30(u32::try_from(code.len()).unwrap_or(u32::MAX));
        w.write_bytes(code);
        w.write_u30(0); // exceptions
        w.write_u30(0); // traits
    }
    w.into_bytes()
}

#[test]
fn whole_file_good_and_bad_bodies() {
    let good = abc_bytes(&[(0, vec![0x20, 0x47], 1)], 1, 1);
    let r = verify_abc(&good).expect("well-formed file");
    assert!(r.is_ok(), "failures: {:?}", r.failures);
    assert_eq!(r.bodies_checked, 1);

    // Two bodies: first passes, second underflows; failures collect.
    let mixed = abc_bytes(&[(0, vec![0x20, 0x47], 1), (1, vec![0x29, 0x47], 1)], 2, 1);
    let r = verify_abc(&mixed).expect("decodable file");
    assert_eq!(r.bodies_checked, 2);
    assert_eq!(r.failures.len(), 1);
    assert_eq!(r.failures[0].body, 1);
    assert!(matches!(
        r.failures[0].error,
        VerifyError::StackUnderflow { .. }
    ));

    // Body owner past the method table.
    let orphan = abc_bytes(&[(7, vec![0x47], 0)], 1, 1);
    let r = verify_abc(&orphan).expect("decodable file");
    assert_eq!(r.failures.len(), 1);
    assert!(matches!(
        r.failures[0].error,
        VerifyError::InvalidMethodIndex { .. }
    ));
}

#[test]
fn emitted_vector_literal_ctor_verifies() {
    // Regression (found via the golden-harness VERIFY_ABC sweep):
    // `gen_vector_value` recorded `construct 1` with delta 0 instead
    // of -1, leaving a phantom stack slot that the ctor epilogue
    // turned into a stray `pop` on an empty stack in this iinit.
    let src = "package { public class C { \
               private var vec:Vector.<int> = new <int>[1, 2, 3]; \
               public function C() { super(); } } }";
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    let (bytes, _stats) = ash_abc_emit::emit_program(&prog).expect("fixture must emit");
    let report = verify_abc(&bytes).expect("emitted ABC must decode");
    assert!(report.is_ok(), "failures: {:?}", report.failures);
}

#[test]
fn malformed_never_panics() {
    let good = abc_bytes(&[(0, vec![0x20, 0x47], 1)], 1, 1);
    // Every truncation must return (Ok or Err), never panic.
    for n in 0..good.len() {
        let _ = verify_abc(&good[..n]);
    }
    // Deterministic single-byte corruptions across the whole file.
    let mut state: u32 = 0x1234_5678;
    for i in 0..good.len() {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mut bytes = good.clone();
        bytes[i] ^= u8::try_from((state >> 24) & 0xff).unwrap_or(0xff) | 1;
        let _ = verify_abc(&bytes);
    }
    let _ = verify_abc(&[]);
    let _ = verify_abc(&[0xff, 0xff, 0xff, 0xff]);
}
