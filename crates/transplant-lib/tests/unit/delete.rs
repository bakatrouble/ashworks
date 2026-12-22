// SPDX-License-Identifier: LGPL-3.0-or-later

use crate::common::{body, idx_class, idx_method, idx_mn, idx_ns, idx_string, method};
use ash_abc_core::operands::PoolDomain;
use ash_transplant_lib::delete::{Valve, shift};
use ash_transplant_lib::merge::transplant_replace_batch;
use ash_transplant_lib::walk;
use swf::avm2::types::Index;
use swf::avm2::types::{
    AbcFile, Class, ConstantPool, Instance, Multiname, Namespace, Script, Trait, TraitKind,
};

/// Two scripts, each with its own script-init + iinit/cinit methods:
/// pkg.Foo (script 0, class 0, methods 0-1), pkg.Bar (script 1, class 1,
/// methods 2-3). Script-init bodies hold the `newclass` refs.
fn two_class_app() -> AbcFile {
    let pool = ConstantPool {
        ints: vec![],
        uints: vec![],
        doubles: vec![],
        strings: vec![b"pkg".to_vec(), b"Foo".to_vec(), b"Bar".to_vec()],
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
    };
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: pool,
        methods: vec![method(0), method(0), method(0), method(0)],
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
                traits: vec![Trait {
                    name: idx_mn(1),
                    kind: TraitKind::Class {
                        slot_id: 1,
                        class: idx_class(0),
                    },
                    metadata: vec![],
                    is_final: false,
                    is_override: false,
                }],
            },
            Script {
                init_method: idx_method(2),
                traits: vec![Trait {
                    name: idx_mn(2),
                    kind: TraitKind::Class {
                        slot_id: 1,
                        class: idx_class(1),
                    },
                    metadata: vec![],
                    is_final: false,
                    is_override: false,
                }],
            },
        ],
        method_bodies: vec![
            body(0, vec![0x58, 0x00]), // Foo script init: newclass Foo(class 0)
            body(1, vec![]),           // Foo iinit
            body(2, vec![0x58, 0x01]), // Bar script init: newclass Bar(class 1)
            body(3, vec![]),           // Bar iinit
        ],
    }
}

/// Minimal fresh ABC defining only pkg.Bar.
fn fresh_bar() -> AbcFile {
    AbcFile {
        major_version: 46,
        minor_version: 16,
        constant_pool: ConstantPool {
            ints: vec![],
            uints: vec![],
            doubles: vec![],
            strings: vec![b"pkg".to_vec(), b"Bar".to_vec()],
            namespaces: vec![Namespace::Package(idx_string(1))],
            namespace_sets: vec![],
            multinames: vec![Multiname::QName {
                namespace: idx_ns(1),
                name: idx_string(2),
            }],
        },
        methods: vec![method(0)],
        metadata: vec![],
        instances: vec![Instance {
            name: idx_mn(1),
            super_name: idx_mn(0),
            is_sealed: true,
            is_final: false,
            is_interface: false,
            protected_namespace: None,
            interfaces: vec![],
            init_method: idx_method(0),
            traits: vec![],
        }],
        classes: vec![Class {
            init_method: idx_method(0),
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: idx_method(0),
            traits: vec![Trait {
                name: idx_mn(1),
                kind: TraitKind::Class {
                    slot_id: 1,
                    class: idx_class(0),
                },
                metadata: vec![],
                is_final: false,
                is_override: false,
            }],
        }],
        method_bodies: vec![],
    }
}

#[test]
fn replaces_matching_script_and_merges_fresh_in_place() {
    let mut app = two_class_app();
    let fresh = fresh_bar(); // defines only Bar
    let rep = transplant_replace_batch(&mut app, &[&fresh])
        .expect("merge")
        .into_iter()
        .next()
        .expect("one report");
    assert_eq!(
        (
            rep.removed_scripts,
            rep.removed_classes,
            rep.removed_methods
        ),
        (1, 1, 2)
    );
    assert_eq!(
        (rep.added_scripts, rep.added_classes, rep.added_methods),
        (1, 1, 1)
    );
    assert_eq!(rep.added_bodies, 0);
    assert_merged_foo_plus_fresh_bar(&app);
}

/// Survivor checks after Bar's replacement: Foo untouched at slot 0, the
/// fresh Bar merged back at slot 1 (delete half removed 2 methods, the
/// merge re-added 1, so 3 methods and 2 bodies remain).
fn assert_merged_foo_plus_fresh_bar(app: &AbcFile) {
    assert_eq!(app.scripts.len(), 2);
    assert_eq!(app.instances.len(), 2);
    assert_eq!(app.classes.len(), 2);
    assert_eq!(app.methods.len(), 3);
    assert_eq!(app.method_bodies.len(), 2);
    assert_foo_survives(app);
    assert_fresh_bar_returns(app);
}

/// Foo untouched at slot 0 (multiname 1), refs intact.
fn assert_foo_survives(app: &AbcFile) {
    assert_eq!(app.instances[0].name.as_u30(), 1);
    assert_eq!(app.instances[0].init_method.as_u30(), 1);
    assert_eq!(app.classes[0].init_method.as_u30(), 1);
    assert_eq!(app.scripts[0].init_method.as_u30(), 0);
    match &app.scripts[0].traits[0].kind {
        TraitKind::Class { class, .. } => assert_eq!(class.as_u30(), 0),
        k => panic!("unexpected trait {k:?}"),
    }
    assert_eq!(app.method_bodies[0].code, vec![0x58, 0x00]);
    assert_eq!(app.method_bodies[0].method.as_u30(), 0);
    assert_eq!(app.method_bodies[1].method.as_u30(), 1);
}

/// Fresh Bar back at slot 1 (fresh method 0 mapped to app method 2).
fn assert_fresh_bar_returns(app: &AbcFile) {
    assert_eq!(app.scripts[1].init_method.as_u30(), 2);
    assert_eq!(app.classes[1].init_method.as_u30(), 2);
    match &app.scripts[1].traits[0].kind {
        TraitKind::Class { class, .. } => assert_eq!(class.as_u30(), 1),
        k => panic!("unexpected trait {k:?}"),
    }
}

#[test]
fn pure_addition_appends() {
    let mut app = two_class_app();
    // Fresh defines pkg.Baz — unknown to the app.
    let mut fresh = fresh_bar();
    fresh.constant_pool.strings.push(b"Baz".to_vec());
    if let Multiname::QName { name, .. } = &mut fresh.constant_pool.multinames[0] {
        *name = idx_string(3);
    }
    let rep = transplant_replace_batch(&mut app, &[&fresh])
        .expect("merge")
        .into_iter()
        .next()
        .expect("one report");
    assert_eq!(
        (
            rep.removed_scripts,
            rep.removed_classes,
            rep.removed_methods
        ),
        (0, 0, 0)
    );
    assert_eq!(app.scripts.len(), 3);
    assert_eq!(app.methods.len(), 5);
}

#[test]
fn unknown_opcode_walks_through_single_byte() {
    // 0x79 is a version twin: unassigned on 46.16. The walker must
    // treat it as a single byte (guessing operands would desync the
    // walk), so refs on both sides are found at their real offsets.
    let code = vec![0x58, 0x05, 0x79, 0x58, 0x01];
    let refs = walk::scan_operands(&code, 16);
    assert_eq!(refs.len(), 2);
    assert_eq!(refs[0].op, 0x58);
    assert_eq!(refs[0].pool, PoolDomain::Class);
    assert_eq!(refs[0].value, 5);
    assert_eq!(refs[1].op, 0x58);
    assert_eq!(refs[1].pool, PoolDomain::Class);
    assert_eq!(refs[1].value, 1);
    assert!(
        refs[1].offset > refs[0].offset,
        "walk stays in stream order"
    );
    // Lone/trailing unknown byte: no refs, no panic.
    assert!(walk::scan_operands(&[0x79], 16).is_empty());
    assert_eq!(walk::scan_operands(&[0x58, 0x01, 0x79], 16).len(), 1);
}

#[test]
fn surviving_cross_class_ref_valves() {
    let mut app = two_class_app();
    // Foo's iinit (kept) news Bar's class: after Bar's removal the ref
    // would dangle (FFDec leaves it; we refuse).
    app.method_bodies[1].code = vec![0x58, 0x01];
    let fresh = fresh_bar();
    match transplant_replace_batch(&mut app, &[&fresh]) {
        Err((Valve::DanglingClassRef { value: 1 }, _)) => {}
        r => panic!("expected DanglingClassRef valve, got {r:?}"),
    }
}

#[test]
fn surviving_cross_method_ref_valves() {
    let mut app = two_class_app();
    // Foo's iinit (kept) callstatics Bar's init (doomed): the == ref
    // would dangle after method compaction.
    app.method_bodies[1].code = vec![0x44, 0x03, 0x01]; // callstatic m3, 1 arg
    let fresh = fresh_bar();
    match transplant_replace_batch(&mut app, &[&fresh]) {
        Err((Valve::DanglingMethodRef { value: 2 }, _)) => {}
        r => panic!("expected DanglingMethodRef valve, got {r:?}"),
    }
}

#[test]
fn non_qname_class_name_valves() {
    // Fresh defines Bar under a Multiname (not QName): the merge valves
    // instead of silently appending it as a pure addition.
    let mut app = two_class_app();
    let mut fresh = fresh_bar();
    fresh.constant_pool.namespace_sets = vec![vec![idx_ns(1)]];
    fresh.constant_pool.multinames[0] = Multiname::Multiname {
        namespace_set: Index::new(1),
        name: idx_string(2),
    };
    match transplant_replace_batch(&mut app, &[&fresh]) {
        Err((Valve::WeirdClassName, 0)) => {}
        r => panic!("expected WeirdClassName valve, got {r:?}"),
    }
}

#[test]
fn shift_math() {
    assert_eq!(shift(&[0], 1), 0);
    assert_eq!(shift(&[0], 0), 0);
    assert_eq!(shift(&[1], 1), 1); // == index stays (delete boundary rule)
    assert_eq!(shift(&[0, 2], 3), 1);
    assert_eq!(shift(&[], 5), 5);
}
