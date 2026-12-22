// SPDX-License-Identifier: LGPL-3.0-or-later
//! AbcIndexing build and
//! lookup over a hand-built in-tree ABC.

use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Method, Script, Trait};
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::class_traits::TraitFilter;
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::{
    AbcIndexing, PropertyDef, TypeRef,
};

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

/// Strings: 1=com.example 2=Foo 3=bar 4=baz 5=qux
/// 6=Object 7=hello. Namespaces: 1=pkg
/// com.example, 2=public. Multinames: 1=
/// com.example::Foo, 2=Object, 3=bar, 4=baz,
/// 5=qux, 6=com.example::hello.
fn fixture_abc() -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"com.example".to_vec(),
            b"Foo".to_vec(),
            b"bar".to_vec(),
            b"baz".to_vec(),
            b"qux".to_vec(),
            b"Object".to_vec(),
            b"hello".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1), (22, 0)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 2, name: 6 },
            Multiname::QName { ns: 2, name: 3 },
            Multiname::QName { ns: 2, name: 4 },
            Multiname::QName { ns: 2, name: 5 },
            Multiname::QName { ns: 1, name: 7 },
        ],
    };
    let methods = vec![
        Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        },
        Method {
            return_type: 2,
            params: vec![],
            name: 3,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        },
    ];
    let instances = vec![Instance {
        name: 1,
        super_name: 2,
        flags: 0,
        protected_ns: 0,
        has_protected_ns: false,
        interfaces: vec![],
        init_method: 0,
        traits: vec![
            trait_(3, 0, 1, 2), // slot bar:Object
            trait_(4, 1, 0, 1), // method baz():Object
        ],
    }];
    let classes = vec![Class {
        init_method: 0,
        traits: vec![trait_(5, 0x06, 1, 2)], // const qux:Object
    }];
    let scripts = vec![Script {
        init_method: 0,
        traits: vec![
            trait_(1, 4, 0, 0), // class Foo
            trait_(6, 0, 1, 0), // slot hello:*
        ],
    }];
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods,
        metadata: vec![],
        instances,
        classes,
        scripts,
        bodies: vec![],
    })
}

fn indexing() -> AbcIndexing {
    AbcIndexing::with_abcs(None, &[fixture_abc()])
}

#[test]
fn index_builds_classes_and_packages() {
    let index = indexing();
    let found = index.find_class("com.example.Foo", Some(0), None);
    assert!(found.is_some());
    assert_eq!(found.unwrap().index, 0);
    assert!(
        index
            .get_package_objects("com.example")
            .contains(&"Foo".to_string())
    );
    assert!(
        index
            .get_package_objects("com.example")
            .contains(&"hello".to_string())
    );
    assert!(index.contains_string("hello"));
    assert!(!index.contains_string("missing"));
    assert!(index.is_instance_of(0, 0, "com.example.Foo"));
    assert!(!index.is_instance_of(0, 0, "com.example.Nope"));
}

#[test]
fn index_find_properties() {
    let index = indexing();
    // Instance slot bar.
    let bar = PropertyDef::new("bar".into(), "com.example.Foo".into(), Some(0), 2, 22);
    let (found, is_static) = index.find_property(&bar, true, true, false).unwrap();
    assert!(!is_static);
    assert_eq!(found.trait_.tag(), 0);
    assert_eq!(found.return_type, TypeRef::Multiname(2));
    assert_eq!(found.value, Some((0, 0)));

    // Static const qux.
    let qux = PropertyDef::new("qux".into(), "com.example.Foo".into(), Some(0), 2, 22);
    let (found, is_static) = index.find_property(&qux, true, true, false).unwrap();
    assert!(is_static);
    assert_eq!(found.trait_.tag(), 6);

    // Method baz: FUNCTION return type, call type Object.
    let baz = PropertyDef::new("baz".into(), "com.example.Foo".into(), Some(0), 2, 22);
    let (found, _) = index.find_property(&baz, true, true, false).unwrap();
    assert_eq!(found.return_type, TypeRef::Function);
    assert_eq!(found.call_return_type, TypeRef::Multiname(2));

    // Misses.
    let nope = PropertyDef::new("nope".into(), "com.example.Foo".into(), Some(0), 2, 22);
    assert!(index.find_property(&nope, true, true, false).is_none());
    assert!(index.find_property(&bar, false, false, false).is_none());
}

#[test]
fn index_script_property_and_class_traits() {
    let index = indexing();
    let hello = index.find_script_property("hello", "com.example").unwrap();
    assert_eq!(hello.trait_.tag(), 0);
    assert_eq!(hello.return_type, TypeRef::Unbounded);

    let traits = index.get_class_traits(
        "com.example.Foo",
        Some(0),
        None,
        TraitFilter::STATIC | TraitFilter::INSTANCE | TraitFilter::PRIVATE | TraitFilter::PROTECTED,
    );
    let names: Vec<(&str, bool)> = traits
        .iter()
        .map(|(def, is_static)| (def.prop_name.as_str(), *is_static))
        .collect();
    assert_eq!(names, vec![("bar", false), ("baz", false), ("qux", true)]);
}
