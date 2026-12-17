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

/// Lexical fixture: script slot `hello` in package
/// `com.example`; multiname 2 references it through
/// a generic (kind 8) namespace of the same name.
fn lexical_fixture_abc() -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![b"".to_vec(), b"com.example".to_vec(), b"hello".to_vec()],
        namespaces: vec![(0, 0), (22, 1), (8, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 2, name: 2 },
        ],
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![trait_(1, 0, 1, 0)],
        }],
        bodies: vec![],
    })
}

#[test]
fn lexical_package_property_name_with_index() {
    use ffdec_lib::flash::abc::avm2::model::avm2_item::format_property::get_lexical_package_property_name;
    use ffdec_lib::graph::dotted_chain::DottedChain;
    use ffdec_lib::graph::model::local_data::LocalData;

    let abc = lexical_fixture_abc();
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let make = |with_index: bool| {
        let mut local_data = LocalData::create(
            vec![],
            &abc,
            std::collections::HashMap::new(),
            vec![],
            std::collections::HashSet::new(),
            -1,
            std::collections::HashSet::new(),
            -1,
            0,
        );
        if with_index {
            local_data.abc_index = Some(Rc::new(index.clone()));
        }
        local_data
    };
    // Java null-abcIndex branch.
    assert_eq!(get_lexical_package_property_name(2, &make(false)), None);
    // Found, not fully qualified: the plain name.
    assert_eq!(
        get_lexical_package_property_name(2, &make(true)),
        Some("hello".to_string())
    );
    // Fully qualified segment: the package chain.
    let mut qualified = make(true);
    qualified.fully_qualified_names = vec![DottedChain::parse_with_suffix(Some("hello"))];
    assert_eq!(
        get_lexical_package_property_name(2, &qualified),
        Some("com.example.hello".to_string())
    );
}

/// Hierarchy fixture: Object <- com.example.Base
/// <- com.example.Sub, plus unindexed Other name.
fn hierarchy_fixture_abc() -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: vec![
            b"".to_vec(),
            b"com.example".to_vec(),
            b"Object".to_vec(),
            b"Base".to_vec(),
            b"Sub".to_vec(),
            b"Other".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1), (22, 0)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 2, name: 2 },
            Multiname::QName { ns: 1, name: 3 },
            Multiname::QName { ns: 1, name: 4 },
            Multiname::QName { ns: 1, name: 5 },
        ],
    };
    let instance = |name: u32, super_name: u32| Instance {
        name,
        super_name,
        flags: 0,
        protected_ns: 0,
        has_protected_ns: false,
        interfaces: vec![],
        init_method: 0,
        traits: vec![],
    };
    let class = || Class {
        init_method: 0,
        traits: vec![],
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![instance(1, 0), instance(2, 1), instance(3, 2)],
        classes: vec![class(), class(), class()],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![trait_(1, 4, 0, 0), trait_(2, 4, 0, 1), trait_(3, 4, 0, 2)],
        }],
        bodies: vec![],
    })
}

#[test]
fn coerce_downcast_display_with_index() {
    use ffdec_lib::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
    use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
    use ffdec_lib::graph::graph_target_item::GraphTargetItem;
    use ffdec_lib::graph::model::local_data::LocalData;
    use ffdec_lib::graph::type_item::TypeItem;

    let abc = hierarchy_fixture_abc();
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let render = |item: &CoerceAvm2Item, with_index: bool| {
        let mut local_data = LocalData::create(
            vec![],
            &abc,
            std::collections::HashMap::new(),
            vec![],
            std::collections::HashSet::new(),
            -1,
            std::collections::HashSet::new(),
            -1,
            0,
        );
        if with_index {
            local_data.abc_index = Some(Rc::new(index.clone()));
        }
        let mut writer = GraphTextWriter::new();
        item.append_to(&mut writer, &local_data);
        writer.as_str().to_string()
    };
    let value =
        || Box::new(TypeItem::from_name(Some("com.example.Sub"))) as Box<dyn GraphTargetItem>;
    let to_other = CoerceAvm2Item::new(
        None,
        None,
        value(),
        Box::new(TypeItem::from_name(Some("com.example.Other"))),
    );
    let to_base = CoerceAvm2Item::new(
        None,
        None,
        value(),
        Box::new(TypeItem::from_name(Some("com.example.Base"))),
    );
    // Downcast to an unrelated known type: displayed.
    assert!(
        render(&to_other, true).contains("Other("),
        "{}",
        render(&to_other, true)
    );
    // Without an index (Java null branch): not displayed.
    assert!(!render(&to_other, false).contains("Other("));
    // Upcast to the direct superclass: not displayed.
    assert!(
        !render(&to_base, true).contains("Base("),
        "{}",
        render(&to_base, true)
    );
}

#[test]
fn index_property_ambiguous_lookup() {
    // Foo with two `bar` traits in different
    // namespace kinds (public vs private).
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
            b"Object".to_vec(),
        ],
        namespaces: vec![(0, 0), (22, 1), (22, 0), (5, 1)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 1, name: 2 },
            Multiname::QName { ns: 2, name: 4 },
            Multiname::QName { ns: 2, name: 3 },
            Multiname::QName { ns: 3, name: 3 },
        ],
    };
    let abc = Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![],
        metadata: vec![],
        instances: vec![Instance {
            name: 1,
            super_name: 2,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 0,
            traits: vec![trait_(3, 0, 1, 0), trait_(4, 0, 2, 0)],
        }],
        classes: vec![Class {
            init_method: 0,
            traits: vec![],
        }],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![trait_(1, 4, 0, 0)],
        }],
        bodies: vec![],
    });
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    assert_eq!(
        index.is_property_ambiguous(Some(0), "bar", "com.example.Foo", false, true),
        Some(true)
    );
    assert_eq!(
        index.is_property_ambiguous(Some(0), "baz", "com.example.Foo", false, true),
        None
    );
}

#[test]
fn namespace_item_resolution_deferreds() {
    use ffdec_lib::flash::abc::avm2::parser::script::namespace_item::NamespaceItem;

    let abc = lexical_fixture_abc();
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));

    // forceResolve finds the package namespace (id 1).
    let mut item = NamespaceItem::from_name("com.example", 22, 7);
    assert!(!item.is_resolved());
    item.force_resolve(&index);
    assert!(item.is_resolved());
    assert_eq!(item.ns_index(), 1);
    assert_eq!(item.get_cpool_index(&index).unwrap(), 1);

    // Kind-8 namespaces must be set manually (Java error).
    let mut manual = NamespaceItem::from_name("com.example", 8, 3);
    let err = manual.get_cpool_index(&index).unwrap_err();
    assert_eq!(err.line, 3);
    assert_eq!(err.text, "Namespace \"com.example\" unresolved");

    // toString (Java kindToStr + raw name; null kind renders "null").
    assert_eq!(
        format!("{}", NamespaceItem::from_name("com.example", 8, 0)),
        "Namespace com.example"
    );
    assert_eq!(
        format!("{}", NamespaceItem::from_name("com.example", 999, 0)),
        "null com.example"
    );

    // Namespace-set lookup: add set [1] to a pool copy.
    let mut owned = (*abc).clone();
    owned.pool.ns_sets.push(vec![1]);
    let index2 = AbcIndexing::with_abcs(None, &[Rc::new(owned)]);
    let mut items = vec![NamespaceItem::from_name("com.example", 22, 0)];
    assert_eq!(
        NamespaceItem::get_cpool_set_index(&index2, &mut items).unwrap(),
        1
    );
    assert!(items[0].is_resolved());
}

#[test]
fn abc_method_indexing_port() {
    use abc::structured::MethodBody;
    use ffdec_lib::flash::abc::AbcMethodIndexing;

    let body = |method: u32, code: Vec<u8>| MethodBody {
        method,
        max_stack: 0,
        max_locals: 0,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code,
        exceptions: vec![],
        traits: vec![],
    };
    let method = || Method {
        return_type: 0,
        params: vec![],
        name: 0,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    };
    let abc = Rc::new(Abc {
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
        methods: vec![method(), method()],
        metadata: vec![],
        instances: vec![Instance {
            name: 0,
            super_name: 0,
            flags: 0,
            protected_ns: 0,
            has_protected_ns: false,
            interfaces: vec![],
            init_method: 0,
            traits: vec![trait_(10, 1, 1, 0)], // method -> info 1
        }],
        classes: vec![Class {
            init_method: 0,
            traits: vec![trait_(11, 2, 1, 0)], // getter -> info 1
        }],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![
                trait_(12, 4, 0, 0), // class 0
                trait_(13, 5, 1, 0), // function -> info 1
                trait_(14, 0, 1, 0), // slot (never matched)
            ],
        }],
        bodies: vec![body(1, vec![8]), body(1, vec![9]), body(0, vec![7])],
    });
    let indexing = AbcMethodIndexing::new(&abc);
    // Duplicate bodies for method 1: last wins (Java put).
    assert_eq!(indexing.find_method_body_index(1), 1);
    assert_eq!(indexing.find_method_body_index(0), 2);
    assert_eq!(indexing.find_method_body_index(9), -1);
    assert_eq!(indexing.find_method_body(1).unwrap().code, vec![9]);
    assert!(indexing.find_method_body(9).is_none());

    // Class descent (instance then static), then the
    // script-level function trait.
    let found = indexing.find_method_traits(0, &[0, 1, 2], 0);
    let names: Vec<u32> = found.iter().map(|trait_| trait_.name).collect();
    assert_eq!(names, vec![10, 11, 13]);
    // Out-of-range body index: empty (guarded).
    assert!(indexing.find_method_traits(0, &[0], 99).is_empty());
}

/// Two classes both named `Foo` in the same package
/// via distinct multiname indices (1 and 3).
fn colliding_classes_abc() -> Abc {
    let instance = |name: u32| Instance {
        name,
        super_name: 2,
        flags: 0,
        protected_ns: 0,
        has_protected_ns: false,
        interfaces: vec![],
        init_method: 0,
        traits: vec![],
    };
    Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![
                b"".to_vec(),
                b"com.example".to_vec(),
                b"Foo".to_vec(),
                b"Object".to_vec(),
            ],
            namespaces: vec![(0, 0), (22, 1), (22, 0)],
            ns_sets: vec![vec![0]],
            multinames: vec![
                Multiname::QName { ns: 0, name: 0 },
                Multiname::QName { ns: 1, name: 2 },
                Multiname::QName { ns: 2, name: 3 },
                Multiname::QName { ns: 1, name: 2 },
            ],
        },
        methods: vec![Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![instance(1), instance(3)],
        classes: vec![
            Class {
                init_method: 0,
                traits: vec![],
            },
            Class {
                init_method: 0,
                traits: vec![],
            },
        ],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![trait_(1, 4, 0, 0), trait_(3, 4, 0, 1)],
        }],
        bodies: vec![],
    }
}

#[test]
fn multiname_usage_detector_and_collision_fixer() {
    use ffdec_lib::flash::abc::avm2::deobfuscation::collision_fixer::fix_collisions_abc;
    use ffdec_lib::flash::abc::usages::multiname_usage_detector::{
        find_all_usage, find_multiname_usage,
    };
    use ffdec_lib::flash::abc::usages::multinames::MultinameUsage;

    let abc = colliding_classes_abc();
    let all = find_all_usage(&abc);
    assert!(
        all[1]
            .iter()
            .any(|usage| matches!(usage, MultinameUsage::ClassName { class_index: 0, .. })),
        "{:?}",
        all[1]
    );
    assert!(
        all[3]
            .iter()
            .any(|usage| matches!(usage, MultinameUsage::ClassName { class_index: 1, .. }))
    );
    let found = find_multiname_usage(&abc, 3, true);
    assert!(
        found
            .iter()
            .any(|usage| matches!(usage, MultinameUsage::ClassName { class_index: 1, .. })),
        "{found:?}"
    );

    let mut owned = abc;
    let fixed = fix_collisions_abc(&mut owned);
    assert_eq!(fixed, 2);
    let name_of = |index: usize| match owned.pool.multinames.get(index) {
        Some(Multiname::QName { name, .. }) => *name,
        other => panic!("unexpected multiname {other:?}"),
    };
    let first = name_of(1);
    assert_eq!(name_of(3), first);
    assert_eq!(
        owned
            .pool
            .strings
            .get(usize::try_from(first).unwrap())
            .map(Vec::as_slice),
        Some(b"Foo_1".as_slice())
    );
}

#[test]
fn abc_root_small_types() {
    use ffdec_lib::flash::abc::{AbcVersion, ClassPath, NotSameException, RenameType};
    use ffdec_lib::graph::dotted_chain::DottedChain;

    // ABCVersion: defaults, compareTo, hashCode, and
    // the upstream always-true equals quirk.
    assert_eq!(AbcVersion::default().to_string(), "46.16");
    assert_eq!(
        AbcVersion::new(47, 16).compare_to(&AbcVersion::default()),
        1
    );
    assert_eq!(
        AbcVersion::new(46, 15).compare_to(&AbcVersion::default()),
        -1
    );
    assert_eq!(AbcVersion::default().java_hash_code(), 22117);
    assert_eq!(AbcVersion::new(1, 2), AbcVersion::new(46, 16));

    // ClassPath.
    let plain = ClassPath::new(None, "Foo".to_string(), None);
    assert_eq!(plain.to_raw_string(), "Foo");
    let packaged = ClassPath::new(
        Some(DottedChain::parse_with_suffix(Some("com.example"))),
        "Foo".to_string(),
        None,
    );
    assert_eq!(packaged.to_raw_string(), "com.example.Foo");
    assert_eq!(packaged.to_string(), "com.example.Foo");
    assert_ne!(plain, packaged);
    assert_eq!(packaged.java_hash_code(), packaged.java_hash_code());

    // RenameType names.
    assert_eq!(RenameType::TypeNumber.name(), "TYPENUMBER");
    assert_eq!(RenameType::RandomWord.name(), "RANDOMWORD");

    // NotSameException hex padding (Helper.formatHex).
    assert_eq!(
        NotSameException::new(255).message,
        "Streams are not the same at pos 000000ff"
    );
    assert_eq!(
        NotSameException::new(-1).message,
        "Streams are not the same at pos ffffffff"
    );
}

#[test]
fn copy_output_stream_port() {
    use std::io::Cursor;

    use ffdec_lib::flash::abc::{AbcOpenException, CopyOutputStream, CopyOutputStreamError};

    // CopyOutputStream pass-through, mismatch, ignoreFirst.
    let mut out: Vec<u8> = Vec::new();
    let mut input = Cursor::new(vec![1_u8, 2, 3]);
    {
        let mut stream = CopyOutputStream::new(&mut out, &mut input);
        stream.write(1).unwrap();
        stream.write(2).unwrap();
        let err = stream.write(9).unwrap_err();
        assert!(matches!(err, CopyOutputStreamError::NotSame(ref e) if e.pos == 3));
    }
    assert_eq!(out, vec![1, 2]);

    let mut out2: Vec<u8> = Vec::new();
    let mut input2 = Cursor::new(vec![7_u8]);
    {
        let mut stream = CopyOutputStream::new(&mut out2, &mut input2);
        stream.ignore_first = 1;
        stream.write(9).unwrap();
        assert_eq!(stream.ignore_first, 0);
    }
    assert_eq!(out2, vec![9]);

    // AbcOpenException message + cause.
    let open = AbcOpenException::new("cannot open");
    assert_eq!(open.to_string(), "cannot open");
    let caused = AbcOpenException::with_cause(
        "outer",
        Box::new(std::io::Error::new(std::io::ErrorKind::NotFound, "missing")),
    );
    assert_eq!(caused.to_string(), "outer");
    assert!(std::error::Error::source(&caused).is_some());
}
