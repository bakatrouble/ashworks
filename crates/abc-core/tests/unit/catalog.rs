//! ClassCatalog tests: build from a hand-built model,
//! check base/members/details/meta projections.

use ash_abc_core::catalog::{ClassCatalog, NsKindFact};
use ash_abc_core::constant_pool::{C_PACKAGE_NS, ConstantPool, Multiname};
use ash_abc_core::model::{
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
use std::collections::HashSet;

use ash_abc_core::catalog::{
    CatalogClassMeta, CatalogLibraryMember, CatalogMember, CatalogMemberDetail, ClassInfo,
    LibraryMemberKindFact, NamespaceFact, decode_catalog, encode_catalog,
};

#[expect(
    clippy::too_many_lines,
    reason = "one fixture covering every codec field"
)]
fn sample_catalog() -> ClassCatalog {
    ClassCatalog::from_parts(
        vec![ClassInfo {
            qname: Some("flash.display.Sprite".to_string()),
            qname_swc: Some("flash.display.Sprite".to_string()),
            base: Some("flash.display.DisplayObject".to_string()),
            base_swc: None,
            interfaces: vec!["flash.events.IEventDispatcher".to_string()],
            interface_candidates: vec![
                "flash.events.IEventDispatcher".to_string(),
                "flash.accessibility.AccessibilityImplementation".to_string(),
            ],
            is_interface: false,
            is_final: false,
            is_dynamic: true,
            members: vec![CatalogMember {
                name: "addChild".to_string(),
                type_name: Some("void".to_string()),
                writable: true,
                is_method: true,
                percent_proxy: false,
                percent_proxy_name: Some("addChild".to_string()),
                format: None,
                instance_type: Some("flash.display.DisplayObject".to_string()),
                array_element_type: None,
                bindable: true,
                bindable_events: vec![("childAdded".to_string(), true)],
                is_const: false,
                is_static: false,
                bindable_style: true,
                is_getter: false,
                is_setter: true,
            }],
            member_details: vec![CatalogMemberDetail {
                name: "getChildAt".to_string(),
                namespaces: vec![
                    NamespaceFact {
                        kind: NsKindFact::Public,
                        uri: String::new(),
                    },
                    NamespaceFact {
                        kind: NsKindFact::Custom,
                        uri: "http://example/ns".to_string(),
                    },
                ],
                has_get: true,
                has_set: false,
                has_method: true,
                is_static: true,
                is_const: false,
                is_final: true,
                is_data: false,
                param_types: vec!["int".to_string(), "?".to_string()],
                value_type: Some("*".to_string()),
                init_null: true,
            }],
            meta: CatalogClassMeta {
                default_property: Some("children".to_string()),
                styles: vec![(
                    "color".to_string(),
                    Some("uint".to_string()),
                    Some("Color".to_string()),
                )],
                excludes: vec![("width".to_string(), "layout".to_string())],
                effects: vec!["resize".to_string()],
                events: vec!["click".to_string()],
                event_types: vec![("click".to_string(), "flash.events.MouseEvent".to_string())],
                imxmlobject: true,
                deprecated: Some((Some("1.0".to_string()), None, Some("use other".to_string()))),
                bindable: false,
                bindable_events: vec![("ready".to_string(), false)],
                frame_factory_class: Some("spark:Foo".to_string()),
            },
            skin_parts: vec![("labelDisplay".to_string(), true)],
            library_members: vec![(
                "stage".to_string(),
                CatalogLibraryMember {
                    kind: LibraryMemberKindFact::Getter,
                    return_type: "flash.display.Stage".to_string(),
                    namespace_uri: String::new(),
                    namespace_kind: 0x16,
                    is_final: false,
                    also_getter: false,
                    also_setter: true,
                },
            )],
            member_returns: vec![(
                "getChildAt".to_string(),
                "flash.display.DisplayObject".to_string(),
            )],
            interface_members: vec!["addEventListener".to_string()],
            instance_members: Vec::new(),
            static_members: vec![(
                "VERSION".to_string(),
                CatalogLibraryMember {
                    kind: LibraryMemberKindFact::Field,
                    return_type: "String".to_string(),
                    namespace_uri: "public".to_string(),
                    namespace_kind: 0x18,
                    is_final: true,
                    also_getter: true,
                    also_setter: false,
                },
            )],
        }],
        HashSet::from(["flash.utils.getTimer".to_string()]),
        vec![(
            "mx.core.mx_internal".to_string(),
            "http://mx/core".to_string(),
        )],
        vec![(
            "flash.display.Sprite".to_string(),
            "Event".to_string(),
            vec![
                (Some("name".to_string()), Some("click".to_string())),
                (None, None),
            ],
        )],
    )
}

#[test]
fn round_trip_preserves_catalog() {
    let catalog = sample_catalog();
    let bytes = encode_catalog(&catalog);
    assert_eq!(decode_catalog(&bytes), Some(catalog));
}

#[test]
fn corrupt_inputs_miss() {
    let bytes = encode_catalog(&sample_catalog());
    assert_eq!(decode_catalog(&bytes[..bytes.len() - 1]), None);
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert_eq!(decode_catalog(&trailing), None);
    let mut bad_magic = bytes.clone();
    bad_magic[0] = b'X';
    assert_eq!(decode_catalog(&bad_magic), None);
    assert_eq!(decode_catalog(&[]), None);
}
