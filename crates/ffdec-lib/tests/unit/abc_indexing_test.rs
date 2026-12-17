// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-44 tests: AbcIndexing build and
//! lookup over a hand-built in-tree ABC.

use std::rc::Rc;

use abc::constant_pool::{ConstantPool, Multiname};
use abc::structured::{Abc, Class, Instance, Method, Script, Trait};
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::{
    AbcIndexing, PropertyDef, TypeRef, is_cyclic_type_name, multiname_to_type,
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
            trait_(4, 1, 1, 0), // method baz():Object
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
        true,
        true,
        false,
        true,
        true,
    );
    let names: Vec<(&str, bool)> = traits
        .iter()
        .map(|(def, is_static)| (def.prop_name.as_str(), *is_static))
        .collect();
    assert_eq!(names, vec![("bar", false), ("baz", false), ("qux", true)]);
}

/// ABC where `Foo` carries a protected namespace
/// (index 3, here of private kind so the
/// `PropertyDef` ctor retains it) and one trait
/// defined in it.
fn protected_fixture_abc() -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"com.example".to_vec(),
            b"Foo".to_vec(),
            b"secret".to_vec(),
            b"Object".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1), (22, 0), (5, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 2, name: 4 },
            Multiname::QName { ns: 3, name: 3 },
        ],
    };
    let methods = vec![Method {
        return_type: 0,
        params: vec![],
        name: 0,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    }];
    let instances = vec![Instance {
        name: 1,
        super_name: 2,
        flags: 0,
        protected_ns: 3,
        has_protected_ns: true,
        interfaces: vec![],
        init_method: 0,
        traits: vec![trait_(3, 0, 1, 0)],
    }];
    let classes = vec![Class {
        init_method: 0,
        traits: vec![],
    }];
    let scripts = vec![Script {
        init_method: 0,
        traits: vec![trait_(1, 4, 0, 0)],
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

#[test]
fn index_find_property_protected_tail() {
    let index = AbcIndexing::with_abcs(None, &[protected_fixture_abc()]);
    let prop = PropertyDef::new("secret".into(), "com.example.Foo".into(), None, 0, -1);
    // Without the protected retry the trait (stored
    // under the retained private-ns key) is missed.
    assert!(index.find_property(&prop, true, true, false).is_none());
    let (found, is_static) = index.find_property(&prop, true, true, true).unwrap();
    assert!(!is_static);
    assert_eq!(found.trait_.tag(), 0);
}

#[test]
fn index_find_property_parent_index_tail() {
    let parent = AbcIndexing::with_abcs(None, &[fixture_abc()]);
    let child = AbcIndexing::with_parent(Some(Box::new(parent)));
    let bar = PropertyDef::new("bar".into(), "com.example.Foo".into(), None, 0, -1);
    let (found, is_static) = child.find_property(&bar, true, true, false).unwrap();
    assert!(!is_static);
    assert_eq!(found.trait_.tag(), 0);
}

#[test]
fn index_find_property_type_or_call_type() {
    let index = indexing();
    let cls =
        ffdec_lib::graph::dotted_chain::DottedChain::parse_with_suffix(Some("com.example.Foo"));
    let (ret, call_ret, found_static) =
        index.find_property_type_or_call_type(&cls, "bar", 2, Some(0), 22, true, true, true);
    assert_eq!(ret, TypeRef::Multiname(2));
    assert_eq!(call_ret, TypeRef::Unbounded);
    assert_eq!(found_static, Some(false));

    let (ret, call_ret, found_static) =
        index.find_property_type_or_call_type(&cls, "nope", 0, None, -1, true, true, true);
    assert_eq!(ret, TypeRef::Unknown);
    assert_eq!(call_ret, TypeRef::Unknown);
    assert_eq!(found_static, None);
}

#[test]
fn index_remove_refresh_select() {
    let abc = fixture_abc();
    let mut index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    assert!(index.find_class("com.example.Foo", Some(0), None).is_some());

    // select_abc on an unknown ABC adds it.
    let empty = Rc::new(Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![Vec::new()],
            namespaces: vec![(0, 0)],
            ns_sets: vec![vec![0]],
            multinames: vec![Multiname::QName { ns: 0, name: 0 }],
        },
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    });
    index.select_abc(empty.clone());
    assert_eq!(index.abcs().len(), 2);
    assert!(
        index
            .get_selected_abc_rc()
            .is_some_and(|rc| Rc::ptr_eq(&rc, &empty))
    );

    // Removing the first ABC drops its classes and
    // shifts the empty ABC to position 0.
    index.remove_abc(&abc);
    assert_eq!(index.abcs().len(), 1);
    assert!(index.find_class("com.example.Foo", Some(0), None).is_none());

    // Refresh re-adds it (now selected at the end).
    index.refresh_abc(&abc);
    assert_eq!(index.abcs().len(), 2);
    assert!(index.find_class("com.example.Foo", Some(1), None).is_some());
    assert!(
        index
            .get_selected_abc_rc()
            .is_some_and(|rc| Rc::ptr_eq(&rc, &abc))
    );

    // refresh_selected re-indexes in place.
    index.refresh_selected();
    assert_eq!(index.abcs().len(), 2);
    assert!(index.find_class("com.example.Foo", Some(1), None).is_some());
}

#[test]
fn index_property_def_key_equality_and_display() {
    // Java equals/hashCode ignore the owning ABC
    // (AbcIndexing.java:239-274).
    let a = PropertyDef::new("x".into(), "P".into(), Some(0), 5, 5);
    let b = PropertyDef::new("x".into(), "P".into(), Some(3), 5, 5);
    assert_eq!(a, b);
    let mut set = std::collections::HashSet::new();
    set.insert(a.clone());
    assert!(set.contains(&b));
    assert_eq!(format!("{a}"), "P:x[ns:5]");
    assert_eq!(a.get_property_name(), "x");
    assert_eq!(a.get_prop_ns_string(), None);

    let mut with_ns = PropertyDef::with_ns_string("y".into(), "Q".into());
    with_ns.prop_ns_string = Some("custom".into());
    assert_eq!(format!("{with_ns}"), "Q:y[ns: custom]");
    assert_eq!(with_ns.get_prop_ns_string(), Some("custom"));
}

#[test]
fn index_multiname_to_type_shapes() {
    // Pool: 1=Vector (public), 2=Object (public),
    // 3=typename(1, [2, 0]), 4=typename(1, [4])
    // (cyclic), 5=private-ns QName.
    let abc = Rc::new(Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![
                b"".to_vec(),
                b"Vector".to_vec(),
                b"Object".to_vec(),
                b"hidden".to_vec(),
            ],
            namespaces: vec![(0, 0), (22, 0), (5, 0)],
            ns_sets: vec![vec![0]],
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 1, name: 1 },
                Multiname::QName { ns: 1, name: 2 },
                Multiname::TypeName {
                    name: 1,
                    params: vec![2, 0],
                },
                Multiname::TypeName {
                    name: 1,
                    params: vec![4],
                },
                Multiname::QName { ns: 2, name: 3 },
            ],
        },
        methods: vec![],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    });
    let pool = Avm2ConstantPool::new(abc);
    let used = std::collections::HashSet::new();
    assert_eq!(multiname_to_type(&pool, &used, 0), Some(TypeRef::Unbounded));
    assert_eq!(
        multiname_to_type(&pool, &used, 2),
        Some(TypeRef::Multiname(2))
    );
    assert_eq!(
        multiname_to_type(&pool, &used, 3),
        Some(TypeRef::ApplyType {
            base: Box::new(TypeRef::Multiname(1)),
            params: vec![TypeRef::Multiname(2), TypeRef::Null],
        })
    );
    assert!(is_cyclic_type_name(&pool, 4));
    assert_eq!(multiname_to_type(&pool, &used, 4), None);
    assert_eq!(
        multiname_to_type(&pool, &used, 5),
        Some(TypeRef::Private(5))
    );
}
