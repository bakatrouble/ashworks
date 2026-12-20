// SPDX-License-Identifier: LGPL-3.0-or-later

use crate::common::{body, idx_class, idx_method, idx_mn, idx_ns, idx_string, method};
use ash_inspect::render_symbolic_abc;
use ash_transplant_lib::merge::transplant_replace_batch;
use swf::avm2::types::{
    AbcFile, Class, ConstantPool, Instance, Multiname, Namespace, Script, Trait, TraitKind,
};

fn tclass(name: u32, ci: u32) -> Trait {
    Trait {
        name: idx_mn(name),
        kind: TraitKind::Class {
            slot_id: 1,
            class: idx_class(ci),
        },
        metadata: vec![],
        is_final: false,
        is_override: false,
    }
}

fn two_class_app() -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: ConstantPool {
            ints: vec![],
            uints: vec![],
            doubles: vec![],
            strings: vec![
                b"pkg".to_vec(),
                b"Foo".to_vec(),
                b"Bar".to_vec(),
                b"init".to_vec(),
            ],
            namespaces: vec![Namespace::Package(idx_string(1))],
            namespace_sets: vec![],
            multinames: vec![
                Multiname::QName {
                    namespace: idx_ns(1),
                    name: idx_string(2),
                },
                Multiname::QName {
                    namespace: idx_ns(1),
                    name: idx_string(3),
                },
            ],
        },
        methods: vec![method(4), method(4), method(4), method(4)],
        metadata: vec![],
        instances: vec![
            Instance {
                name: idx_mn(1),
                super_name: idx_mn(0),
                is_sealed: true,
                is_final: false,
                is_interface: false,
                protected_namespace: None,
                interfaces: vec![],
                init_method: idx_method(1),
                traits: vec![],
            },
            Instance {
                name: idx_mn(2),
                super_name: idx_mn(0),
                is_sealed: true,
                is_final: false,
                is_interface: false,
                protected_namespace: None,
                interfaces: vec![],
                init_method: idx_method(3),
                traits: vec![],
            },
        ],
        classes: vec![
            Class {
                init_method: idx_method(1),
                traits: vec![],
            },
            Class {
                init_method: idx_method(3),
                traits: vec![],
            },
        ],
        scripts: vec![
            Script {
                init_method: idx_method(0),
                traits: vec![tclass(1, 0)],
            },
            Script {
                init_method: idx_method(2),
                traits: vec![tclass(2, 1)],
            },
        ],
        method_bodies: vec![
            body(0, vec![0x58, 0x00]),
            body(1, vec![]),
            body(2, vec![0x58, 0x01]),
            body(3, vec![]),
        ],
    }
}

fn fresh_foo() -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: ConstantPool {
            ints: vec![],
            uints: vec![],
            doubles: vec![],
            strings: vec![
                b"pkg".to_vec(),
                b"Foo".to_vec(),
                b"freshFoo".to_vec(),
                b"init".to_vec(),
            ],
            namespaces: vec![Namespace::Package(idx_string(1))],
            namespace_sets: vec![],
            multinames: vec![Multiname::QName {
                namespace: idx_ns(1),
                name: idx_string(2),
            }],
        },
        methods: vec![method(4), method(4)],
        metadata: vec![],
        instances: vec![Instance {
            name: idx_mn(1),
            super_name: idx_mn(0),
            is_sealed: true,
            is_final: false,
            is_interface: false,
            protected_namespace: None,
            interfaces: vec![],
            init_method: idx_method(1),
            traits: vec![],
        }],
        classes: vec![Class {
            init_method: idx_method(1),
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: idx_method(0),
            traits: vec![tclass(1, 0)],
        }],
        method_bodies: vec![body(0, vec![0x58, 0x00, 0x2c, 0x03]), body(1, vec![])],
    }
}

fn fresh_bar() -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: ConstantPool {
            ints: vec![],
            uints: vec![],
            doubles: vec![],
            strings: vec![
                b"pkg".to_vec(),
                b"Bar".to_vec(),
                b"freshBar".to_vec(),
                b"init".to_vec(),
            ],
            namespaces: vec![Namespace::Package(idx_string(1))],
            namespace_sets: vec![],
            multinames: vec![Multiname::QName {
                namespace: idx_ns(1),
                name: idx_string(2),
            }],
        },
        methods: vec![method(4), method(4)],
        metadata: vec![],
        instances: vec![Instance {
            name: idx_mn(1),
            super_name: idx_mn(0),
            is_sealed: true,
            is_final: false,
            is_interface: false,
            protected_namespace: None,
            interfaces: vec![],
            init_method: idx_method(1),
            traits: vec![],
        }],
        classes: vec![Class {
            init_method: idx_method(1),
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: idx_method(0),
            traits: vec![tclass(1, 0)],
        }],
        method_bodies: vec![body(0, vec![0x58, 0x00, 0x2c, 0x03]), body(1, vec![])],
    }
}

#[test]
fn batch_script_and_class_order_pinned() {
    // Batch transplant of [Foo, Bar]: scripts and classes land in
    // table order Foo then Bar (render_symbolic_abc is symbolic
    // (pool/method-order stable) but lists scripts and classes in
    // table order, so these sections pin the orders exactly).
    // (The former batch-vs-sequential equality asserts are not
    // repeated here.)
    let mut batched = two_class_app();
    let foo = fresh_foo();
    let bar = fresh_bar();
    let reps = transplant_replace_batch(&mut batched, &[&foo, &bar]).expect("batch");
    assert_eq!(reps.len(), 2);
    let dump = render_symbolic_abc(&batched);
    let order_lines = |prefix: &str| -> Vec<String> {
        dump.lines()
            .filter(|l| l.starts_with(prefix))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(
        order_lines("script#"),
        [
            "script#0 init=script0.init traits=1",
            "script#1 init=script1.init traits=1",
        ]
    );
    assert_eq!(
        order_lines("class#"),
        [
            "class#0 name=QName(Package(\"pkg\"):\"Foo\") super=* sealed=true final=false iface=false prot=- ifaces=[]",
            "class#1 name=QName(Package(\"pkg\"):\"Bar\") super=* sealed=true final=false iface=false prot=- ifaces=[]",
        ]
    );
}
