//! ClassCatalog tests (FLEX-296): build from a hand-built model,
//! check base/members/details/meta projections.

use abc_core::catalog::{ClassCatalog, NsKindFact};
use abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use abc_core::model::{
    Abc, Class, Instance, Method, MethodIdx, MultinameIdx, NsIdx, StringIdx, Trait, TraitTag,
    ValueRef,
};

fn fixture() -> Abc {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            Vec::new(),
            b"pkg".to_vec(),
            b"Foo".to_vec(),
            b"bar".to_vec(),
            b"String".to_vec(),
        ],
        namespaces: vec![(0, 0), (C_PACKAGE_NS, 1)],
        ns_sets: vec![Vec::new(), vec![1]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
            Multiname::QName { ns: 1, name: 4 },
        ],
    };
    let method = Method {
        return_type: MultinameIdx(3),
        params: vec![],
        name: StringIdx::ZERO,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    };
    Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![method.clone(), method],
        metadata: vec![],
        instances: vec![Instance {
            name: MultinameIdx(1),
            super_name: MultinameIdx(3),
            flags: 0,
            protected_ns: NsIdx::ZERO,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: MethodIdx(0),
            traits: vec![
                Trait {
                    name: MultinameIdx(2),
                    kind: TraitTag::Slot.wire(),
                    slot_or_disp: 1,
                    target: 3,
                    value: ValueRef::default(),
                    metadata: None,
                },
                Trait {
                    name: MultinameIdx(2),
                    kind: TraitTag::Getter.wire(),
                    slot_or_disp: 0,
                    target: 1,
                    value: ValueRef::default(),
                    metadata: None,
                },
            ],
        }],
        classes: vec![Class {
            init_method: MethodIdx(1),
            traits: vec![],
        }],
        scripts: vec![],
        bodies: vec![],
    }
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "single fixture asserting every catalog projection"
)]
fn catalog_classifies_base_and_members() {
    let abc = fixture();
    let catalog = ClassCatalog::from_abcs([&abc]);
    assert_eq!(catalog.classes().len(), 1);
    let class = &catalog.classes()[0];
    assert_eq!(class.qname.as_deref(), Some("pkg.Foo"));
    assert_eq!(class.qname_swc.as_deref(), Some("pkg.Foo"));
    assert_eq!(class.base.as_deref(), Some("pkg.String"));
    assert!(!class.is_interface);
    assert!(class.is_dynamic, "sealed flag clear => dynamic");
    assert_eq!(class.members.len(), 1);
    let member = &class.members[0];
    assert_eq!(member.name, "bar");
    assert_eq!(member.type_name.as_deref(), Some("pkg.String"));
    assert!(member.writable, "slot/getter pair is writable");
    assert!(member.is_getter);
    // Slot and getter traits stay in separate detail groups
    // (the merge key includes the data/accessor shape).
    assert_eq!(class.member_details.len(), 2);
    let detail = class
        .member_details
        .iter()
        .find(|d| d.is_data)
        .expect("data detail");
    assert!(detail.has_get && detail.has_set && detail.is_data);
    assert_eq!(detail.value_type.as_deref(), Some("pkg.String"));
    assert_eq!(detail.namespaces[0].kind, NsKindFact::Public);
    assert_eq!(detail.namespaces[0].uri, "pkg");
    assert!(catalog.package_functions().is_empty());
    assert!(catalog.namespace_values().is_empty());
    let by_qname = catalog.by_qname();
    assert!(by_qname.contains_key("pkg.Foo"));
}

#[test]
fn catalog_from_payloads_skips_garbage() {
    let catalog = ClassCatalog::from_payloads(&[&[1, 2, 3][..], b""]);
    assert!(catalog.classes().is_empty());
}
