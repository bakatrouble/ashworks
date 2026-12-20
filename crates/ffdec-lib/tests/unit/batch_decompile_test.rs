// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared synthetic multi-body ABC fixture for the batch
//! decompile tests (`synthetic_abc`, used by the deep-recursion
//! and scope-branch tests), plus the panic-message diagnostics
//! test. The FLEX-157 parallel==sequential batch equivalence
//! tests that used to live here were cut by FLEX-261 (user
//! decision: after the pool-only change both sides run the same
//! pool code, so equality holds by construction; the synthetic
//! coverage now stands in via the remaining batch tests).

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::{Abc, Method, MethodBody, Script, Trait};
use ffdec_lib::flash::abc::types::method_body::{decompile_bodies_sequential, panic_message};

/// Multi-body ABC: 8 bodies cycling straight-line
/// code shapes over one pool; methods 0..8.
pub(crate) fn synthetic_abc() -> Abc {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"pack".to_vec(),
            b"Foo".to_vec(),
            b"void".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1), (5, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
        ],
    };
    let methods: Vec<Method> = (0..8)
        .map(|i| Method {
            return_type: 2,
            params: vec![],
            name: i,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        })
        .collect();
    // pushbyte/returnvoid, pushbyte/pop/returnvoid, returnvoid
    let shapes: [Vec<u8>; 3] = [vec![0x24, 5, 0x47], vec![0x24, 9, 0x29, 0x47], vec![0x47]];
    let bodies: Vec<MethodBody> = (0..8u32)
        .map(|i| MethodBody {
            method: i,
            max_stack: 2,
            max_locals: 2,
            init_scope_depth: 0,
            max_scope_depth: 0,
            code: shapes[usize::try_from(i).unwrap_or(0) % 3].clone(),
            exceptions: vec![],
            traits: vec![],
        })
        .collect();
    let method_trait = |name: u32, method: u32| Trait {
        name,
        kind: 1,
        slot_or_disp: 0,
        type_or_target: method,
        value: 0,
        value_kind: 0,
        metadata: None,
    };
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods,
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![method_trait(1, 1), method_trait(2, 0)],
        }],
        bodies,
    }
}
/// FLEX-239: non-string panic payloads must stay diagnostic
/// (boxed errors by display, anything else by payload type),
/// never a bare "unknown panic".
#[test]
fn panic_message_describes_non_string_payloads() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    struct CustomPayload;

    // Formatted/literal panic messages only exist via the
    // panic hook on current toolchains (opaque catch payloads).
    ffdec_lib::flash::abc::types::method_body::install_panic_message_hook();

    let payload = catch_unwind(AssertUnwindSafe(|| std::panic::panic_any(CustomPayload)))
        .expect_err("must panic");
    let msg = panic_message(&payload);
    assert!(
        msg.starts_with("unknown panic (payload type:"),
        "got: {msg}"
    );

    let payload =
        catch_unwind(AssertUnwindSafe(|| panic!("boom {n}", n = 7))).expect_err("must panic");
    assert_eq!(panic_message(&payload), "boom 7");

    let payload =
        catch_unwind(AssertUnwindSafe(|| panic!("literal boom"))).expect_err("must panic");
    assert_eq!(panic_message(&payload), "literal boom");
}

/// FLEX-340: the batch seam must run Java's unconditional
/// convert prelude (`MethodBody.convertMethodBody`,
/// `MethodBody.java:666-676`) before graph building, so
/// `fixJumps` (`AVM2Code.java:3438`) drops branches whose
/// target address is out of range / off-boundary instead of
/// `makeGraph` queueing window `-1` and failing the body
/// with `invalid jump target position -1`. Bodies below:
/// a conditional branch and an unconditional jump, each
/// with a wild negative s24 offset (obfuscator-junk shape
/// from the corpus), followed by `returnvoid`.
#[test]
fn batch_seam_drops_invalid_jump_targets() {
    fn s24(offset: i32) -> [u8; 3] {
        let bytes = offset.cast_unsigned().to_le_bytes();
        [bytes[0], bytes[1], bytes[2]]
    }
    let mut abc = synthetic_abc();
    // pushbyte 1; pushbyte 0; ifeq -> -10000 (invalid);
    // returnvoid. fixJumps removes the ifeq; the pushes and
    // return remain.
    let mut cond = vec![0x24, 1, 0x24, 0, 0x13];
    cond.extend_from_slice(&s24(-10_000));
    cond.push(0x47);
    abc.bodies[0].code = cond;
    // jump -> -10000 (invalid); returnvoid. fixJumps removes
    // the jump outright.
    let mut jump = vec![0x10];
    jump.extend_from_slice(&s24(-10_000));
    jump.push(0x47);
    abc.bodies[1].code = jump;
    let outcomes = decompile_bodies_sequential(&abc, &[0, 1]);
    assert_eq!(outcomes.len(), 2);
    for outcome in &outcomes {
        assert!(
            outcome.is_ok(),
            "invalid-target body {} must decompile after fixJumps, got: {:?}",
            outcome.body_index,
            outcome.failure
        );
    }
}

/// FLEX-338: a garbage setlocal operand near 2^30 (with a
/// matching huge `max_locals` header) must not size any
/// dense per-register table: the declared-register
/// registry is sparse (Java's map), and the reserved-name
/// check suffix-parses. Pre-fix the seam attempted a
/// ~28 GB `vec![None; reg_count]` allocation here.
#[test]
fn batch_seam_huge_setlocal_operand_stays_sparse() {
    fn u30(mut value: u32) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let mut byte = u8::try_from(value & 0x7f).unwrap_or(0);
            value >>= 7;
            if value != 0 {
                byte |= 0x80;
            }
            out.push(byte);
            if value == 0 {
                break;
            }
        }
        out
    }
    let mut abc = synthetic_abc();
    // pushbyte 1; setlocal 500_000_000; returnvoid
    let mut code = vec![0x24, 1, 0x63];
    code.extend(u30(500_000_000));
    code.push(0x47);
    abc.bodies[0].code = code;
    abc.bodies[0].max_locals = 500_000_001;
    abc.bodies[0].max_stack = 2;
    let outcomes = decompile_bodies_sequential(&abc, &[0]);
    assert_eq!(outcomes.len(), 1);
    assert!(
        outcomes[0].is_ok(),
        "huge-operand body must decompile sparsely, got: {:?}",
        outcomes[0].failure
    );
}
