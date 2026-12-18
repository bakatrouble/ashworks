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
use ffdec_lib::flash::abc::types::method_body::panic_message;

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
