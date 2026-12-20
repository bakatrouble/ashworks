// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachable-body selection (Java AS3 exporter
//! roots): scripts seed the scan, class traits pull
//! in class/instance initializers and trait lists,
//! `newfunction` targets and body traits extend it,
//! and for a duplicated method only the last body is
//! selected (Java `ABCMethodIndexing` overwrites in
//! scan order). Orphan bodies — including broken
//! decoy bodies no root references — are excluded.

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Method, MethodBody, Script, Trait};
use ffdec_lib::flash::abc::types::method_body::reachable_body_indices;

fn trait_(kind: u8, type_or_target: u32) -> Trait {
    Trait {
        name: 0,
        kind,
        slot_or_disp: 0,
        type_or_target,
        value: 0,
        value_kind: 0,
        metadata: None,
    }
}

fn method_trait(method: u32) -> Trait {
    trait_(1, method)
}

fn body(method: u32, code: Vec<u8>) -> MethodBody {
    MethodBody {
        method,
        max_stack: 2,
        max_locals: 1,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code,
        exceptions: vec![],
        traits: vec![],
    }
}

/// ABC with methods 0..10: 0 script init, 1 script
/// trait method, 2 orphan, 3 instance init, 4 class
/// init, 5 instance trait, 6 class trait, 7
/// `newfunction` target, 8 body-trait function,
/// 9 duplicated (two bodies, last selected).
fn reachability_abc() -> Abc {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![b"".to_vec(), b"void".to_vec()],
        namespaces: vec![(0, 0)],
        ns_sets: vec![vec![0]],
        multinames: vec![Multiname::QName { ns: 0, name: 0 }],
    };
    let plain_method = Method {
        return_type: 1,
        params: vec![],
        name: 1,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    };
    let mut bodies = vec![
        body(0, vec![0x47]),
        // newfunction 7; pop; returnvoid
        body(1, vec![0x40, 7, 0x29, 0x47]),
        // Orphan decoy: newobject with a huge arg
        // count — converting it would fail typed,
        // but no root references method 2.
        body(2, vec![0x55, 0x8f, 0x4e, 0x47]),
        body(3, vec![0x47]),
        body(4, vec![0x47]),
        body(5, vec![0x47]),
        body(6, vec![0x47]),
        body(7, vec![0x47]),
        body(8, vec![0x47]),
        body(9, vec![0x47]),
        body(9, vec![0x47]),
    ];
    // Body trait: a function trait for method 8.
    bodies[1].traits = vec![trait_(5, 8)];
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![plain_method; 10],
        metadata: vec![],
        instances: vec![Instance {
            name: 0,
            super_name: 0,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 3,
            traits: vec![method_trait(5)],
        }],
        classes: vec![Class {
            init_method: 4,
            traits: vec![method_trait(6)],
        }],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![method_trait(1), method_trait(9), trait_(4, 0)],
        }],
        bodies,
    }
}

#[test]
fn reachable_bodies_follow_exporter_roots() {
    let abc = reachability_abc();
    // Bodies of methods 0,1,3,4,5,6,7,8,9-last; the
    // orphan body 2 and the first duplicate body 9
    // are never converted by the exporter.
    assert_eq!(
        reachable_body_indices(&abc),
        vec![0, 1, 3, 4, 5, 6, 7, 8, 10]
    );
}

#[test]
fn reachable_bodies_empty_without_script_roots() {
    let mut abc = reachability_abc();
    abc.scripts.clear();
    assert_eq!(reachable_body_indices(&abc), Vec::<usize>::new());
}
