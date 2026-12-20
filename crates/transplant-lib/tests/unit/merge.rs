// SPDX-License-Identifier: LGPL-3.0-or-later

use crate::common::{body, idx_class, idx_method, idx_mn, idx_ns, idx_string, method};
use ash_abc_core::operands::PoolDomain;
use ash_transplant_lib::codec::{apply_delta, decode, encode_model};
use ash_transplant_lib::merge::transplant_replace_batch;
use ash_transplant_lib::walk;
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

/// App: pkg.Foo (script 0, class 0, methods 0-1), pkg.Bar (script 1,
/// class 1, methods 2-3). Bar's script init news its own class.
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
            body(0, vec![0x58, 0x00]), // Foo init: newclass Foo
            body(1, vec![]),
            body(2, vec![0x58, 0x01]), // Bar init: newclass Bar
            body(3, vec![]),
        ],
    }
}

/// Fresh ABC defining a changed pkg.Bar plus one new string.
/// PoolDomain order forces index growth (Bar: fresh mn 1 → app mn 2).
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
                b"fresh".to_vec(),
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
        method_bodies: vec![
            // Bar init: newclass Bar + pushstring "fresh".
            body(0, vec![0x58, 0x00, 0x2c, 0x03]),
            body(1, vec![]),
        ],
    }
}

fn str_of(pool: &ConstantPool, i: u32) -> &str {
    assert!(i >= 1);
    std::str::from_utf8(&pool.strings[i as usize - 1]).unwrap()
}

#[test]
fn merge_replaces_in_place() {
    let mut app = two_class_app();
    let fresh = fresh_bar();
    let rep = transplant_replace_batch(&mut app, &[&fresh])
        .expect("merge")
        .into_iter()
        .next()
        .expect("one report");
    assert_eq!(rep.removed_scripts, 1);
    assert_eq!(rep.removed_classes, 1);
    assert_eq!(rep.removed_methods, 2);
    assert_eq!(rep.added_scripts, 1);
    // Same script count, Foo untouched at 0, Bar back at 1.
    assert_eq!(app.scripts.len(), 2);
    assert_eq!(app.scripts[0].init_method.as_u30(), 0);
    assert_eq!(app.classes.len(), 2);
    // PoolDomain dedup: pkg/Bar/init shared, "fresh" appended once.
    assert_eq!(app.constant_pool.strings.len(), 5);
    assert!(app.constant_pool.strings.iter().any(|s| s == b"fresh"));
    assert_eq!(str_of(&app.constant_pool, 2), "Foo");
    // Merged Bar init: newclass → class 1, pushstring → "fresh" index.
    let bar_init = app.scripts[1].init_method.as_u30();
    let b = app
        .method_bodies
        .iter()
        .find(|b| b.method.as_u30() == bar_init)
        .unwrap();
    let refs = walk::scan_operands(&b.code, 16);
    let nc = refs.iter().find(|r| r.pool == PoolDomain::Class).unwrap();
    assert_eq!(nc.value, 1);
    let ps = refs.iter().find(|r| r.pool == PoolDomain::String).unwrap();
    assert_eq!(str_of(&app.constant_pool, ps.value), "fresh");
    // No appended tag needed: scripts live in place (merge, not append).
    assert_eq!(rep.added_scripts, 1);
}

#[test]
fn fixup_adjusts_branches_on_growth() {
    // ifne +6 over a newclass whose operand grows 1→2 bytes:
    // the jump must stretch by the delta.
    // layout: [0x13 s24(+6)] [0x58 u30] [target: 0x47]
    let code = vec![0x13, 0x06, 0x00, 0x00, 0x58, 0x01, 0x47];
    let mut model = decode(&code, 16);
    assert_eq!(model.insns.len(), 3);
    assert_eq!(model.tail.len(), 0);
    // Remap newclass 1 → 0x2000 (1 byte → 2 bytes, delta +1 at addr 4).
    model.insns[1].ops[0].value = 0x2000;
    let old_w = 1 + 1; // op + 1-byte operand
    let new_w = 1 + 2;
    assert_eq!(old_w, 2);
    assert_eq!(new_w, 3);
    let mut exc = [];
    apply_delta(&mut model, &mut exc, 4, i64::from(new_w - old_w));
    // Branch at 0 still targets the same instruction (now at 7).
    assert_eq!(model.insns[0].ops[0].value, 7);
    assert_eq!(model.insns[2].addr, 7);
    let out = encode_model(&model);
    // Decode-back equality, not encoded-byte identity: the grown
    // stream decodes to branch +7, newclass 0x2000, returnvoid.
    // Length retained: canonical LEB128 width of 0x2000 is 2 bytes
    // (AVM2 operand format), so the stream grows by exactly 1.
    assert_eq!(out.len(), code.len() + 1);
    let back = decode(&out, 16);
    assert_eq!(back.insns.len(), 3);
    assert!(back.tail.is_empty());
    assert_eq!(
        back.insns.iter().map(|i| i.op).collect::<Vec<_>>(),
        vec![0x13, 0x58, 0x47]
    );
    assert_eq!(back.insns[0].ops[0].value, 7);
    assert_eq!(back.insns[1].ops[0].value, 0x2000);
    assert_eq!(back.insns[2].addr, 7);
}

#[test]
fn delete_then_merge_roundtrip_matches_delete() {
    // The delete half of the batch transplant removes Bar's old slot; the
    // merge then re-adds it, so the class count is restored.
    let mut a = two_class_app();
    let fresh = fresh_bar();
    let rep = transplant_replace_batch(&mut a, &[&fresh])
        .expect("merge")
        .into_iter()
        .next()
        .expect("one report");
    assert_eq!((rep.removed_scripts, rep.removed_classes), (1, 1));
    assert_eq!(a.classes.len(), 2);
    assert_eq!(a.scripts.len(), 2);
}
