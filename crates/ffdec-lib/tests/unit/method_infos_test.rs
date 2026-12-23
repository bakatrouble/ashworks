// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getMethodInfos` hierarchy
//! (`ABC.getGlobalTraitId` METHOD branch, trait
//! dispatch, `ScriptPack.getMethodInfos`).

use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Script, Trait};
use ffdec_lib::flash::abc::types::traits::trait_convert::script_pack::ScriptPackExt;
use ffdec_lib::flash::abc::types::traits::trait_convert::{
    TRAIT_CLASS_INITIALIZER, TRAIT_INSTANCE_INITIALIZER, TRAIT_SCRIPT_INITIALIZER, TRAIT_UNKNOWN,
};
use ffdec_lib::flash::abc::types::traits::trait_convert::{
    global_trait_id, script_packs, trait_get_method_infos, traits_get_method_infos,
};
use ffdec_lib::flash::search::MethodId;

fn trait_(name: u32, kind: u8, slot_or_disp: u32, type_or_target: u32) -> Trait {
    Trait {
        name,
        kind,
        slot_or_disp,
        type_or_target,
        value: 0,
        value_kind: 0,
        metadata: None,
    }
}

/// ABC with one class: static method-info 11
/// (cinit 21), instance method-info 10 + slot
/// (iinit 20); script: class trait + method
/// info 12 (sinit 30).
fn fixture_abc() -> Rc<Abc> {
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![b"".to_vec(), b"pack".to_vec(), b"x".to_vec(), b"y".to_vec()],
            namespaces: vec![(0, 0), (22, 1)],
            ns_sets: vec![vec![0]],
            // Indices 4/5 (script trait names) are
            // package-kind so pack grouping sees them.
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 1, name: 2 },
                Multiname::QName { ns: 1, name: 3 },
            ],
        },
        methods: vec![],
        metadata: vec![],
        instances: vec![Instance {
            name: 0,
            super_name: 0,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 20,
            traits: vec![trait_(1, 1, 0, 10), trait_(2, 0, 3, 0)],
        }],
        classes: vec![Class {
            init_method: 21,
            traits: vec![trait_(3, 1, 0, 11)],
        }],
        scripts: vec![Script {
            init_method: 30,
            traits: vec![trait_(4, 4, 0, 0), trait_(5, 1, 0, 12)],
        }],
        bodies: vec![],
    })
}

#[test]
fn global_trait_id_offsets_instance_traits() {
    let abc = fixture_abc();
    // Script-level and static positions keep index.
    assert_eq!(global_trait_id(&abc, true, 0, 0), 0);
    assert_eq!(global_trait_id(&abc, false, -1, 7), 7);
    // Instance traits offset by the static count (1).
    assert_eq!(global_trait_id(&abc, false, 0, 0), 1);
    assert_eq!(global_trait_id(&abc, false, 0, 1), 2);
}

#[test]
fn trait_list_method_infos_use_global_ids() {
    let abc = fixture_abc();
    let mut out: Vec<MethodId> = Vec::new();
    traits_get_method_infos(&abc, &abc.instances[0].traits, false, 0, &mut out);
    // Slot trait (index 1) contributes nothing.
    assert_eq!(out, vec![MethodId::new(1, 0, 10)]);

    let mut out: Vec<MethodId> = Vec::new();
    traits_get_method_infos(&abc, &abc.classes[0].traits, true, 0, &mut out);
    assert_eq!(out, vec![MethodId::new(0, 0, 11)]);
}

#[test]
fn class_trait_method_infos_expand_initializers() {
    let abc = fixture_abc();
    let class_trait = &abc.scripts[0].traits[0];
    let mut out: Vec<MethodId> = Vec::new();
    trait_get_method_infos(&abc, class_trait, TRAIT_UNKNOWN, -1, &mut out);
    assert_eq!(
        out,
        vec![
            MethodId::new(TRAIT_CLASS_INITIALIZER, 0, 21),
            MethodId::new(TRAIT_INSTANCE_INITIALIZER, 0, 20),
            MethodId::new(0, 0, 11),
            MethodId::new(1, 0, 10),
        ]
    );
}

#[test]
fn script_pack_method_infos_start_with_script_initializer() {
    let abc = fixture_abc();
    let packs = script_packs(&abc, 0, None);
    assert!(!packs.is_empty(), "{packs:?}");
    let mut out: Vec<MethodId> = Vec::new();
    for pack in &packs {
        pack.get_method_infos(&mut out);
    }
    assert_eq!(out[0], MethodId::new(TRAIT_SCRIPT_INITIALIZER, -1, 30));
    assert!(out.contains(&MethodId::new(TRAIT_CLASS_INITIALIZER, 0, 21)));
    assert!(out.contains(&MethodId::new(TRAIT_INSTANCE_INITIALIZER, 0, 20)));
    assert!(out.contains(&MethodId::new(TRAIT_UNKNOWN, -1, 12)));
}
