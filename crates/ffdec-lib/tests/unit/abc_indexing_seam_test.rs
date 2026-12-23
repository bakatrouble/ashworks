// SPDX-License-Identifier: LGPL-3.0-or-later
//! AbcIndexing seam tests: lexical package property lookup,
//! NamespaceItem resolution, ABCMethodIndexing, usages
//! detector + collision fixer, and the flash/abc root
//! types. Split from `abc_indexing_completion_test` to
//! keep the file under the layout limit.

use ffdec_lib::graph::model::local_data::CreateInputs;
use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Class, Instance, Method, Script, Trait};
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::graph::item_arena::alloc_current;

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
    use ffdec_lib::graph::model::local_data::LocalDataParts;

    let abc = lexical_fixture_abc();
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let make = |with_index: bool| {
        let mut local_data = LocalDataParts::create(
            0,
            &CreateInputs {
                call_stack: vec![],
                abc: &abc,
                local_reg_names: std::collections::HashMap::new(),
                fully_qualified_names: vec![],
                seen_methods: std::collections::HashSet::new(),
                swf_version: -1,
                used_deobfuscations: std::collections::HashSet::new(),
                class_index: -1,
            },
        );
        if with_index {
            local_data.shared.abc_index = Some(Rc::new(index.clone()));
        }
        local_data
    };
    // Java null-abcIndex branch.
    assert_eq!(
        get_lexical_package_property_name(2, &make(false).shared, &make(false).state),
        None
    );
    // Found, not fully qualified: the plain name.
    assert_eq!(
        get_lexical_package_property_name(2, &make(true).shared, &make(true).state),
        Some("hello".to_string())
    );
    // Fully qualified segment: the package chain.
    let mut qualified = make(true);
    qualified.state.fully_qualified_names = vec![DottedChain::parse_with_suffix(Some("hello"))];
    assert_eq!(
        get_lexical_package_property_name(2, &qualified.shared, &qualified.state),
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
    use ffdec_lib::graph::item_enum::GraphItem;
    use ffdec_lib::graph::model::local_data::LocalDataParts;
    use ffdec_lib::graph::type_item::TypeItem;

    let abc = hierarchy_fixture_abc();
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let render = |item: &CoerceAvm2Item, with_index: bool| {
        let mut local_data = LocalDataParts::create(
            0,
            &CreateInputs {
                call_stack: vec![],
                abc: &abc,
                local_reg_names: std::collections::HashMap::new(),
                fully_qualified_names: vec![],
                seen_methods: std::collections::HashSet::new(),
                swf_version: -1,
                used_deobfuscations: std::collections::HashSet::new(),
                class_index: -1,
            },
        );
        if with_index {
            local_data.shared.abc_index = Some(Rc::new(index.clone()));
        }
        let writer = GraphItem::from(item.arena_copy())
            .tokens(&local_data.shared, &local_data.state)
            .render_as3();
        writer.as_str().to_string()
    };
    let value = || GraphItem::from(TypeItem::from_name(Some("com.example.Sub")));
    let to_other = CoerceAvm2Item::new(
        None,
        None,
        alloc_current(value()),
        alloc_current(Box::new(TypeItem::from_name(Some("com.example.Other")))),
    );
    let to_base = CoerceAvm2Item::new(
        None,
        None,
        alloc_current(value()),
        alloc_current(Box::new(TypeItem::from_name(Some("com.example.Base")))),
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
fn abc_method_indexing_port() {
    use ash_abc_core::structured::MethodBody;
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
            traits: vec![trait_(10, 1, 0, 1)], // method -> info 1
        }],
        classes: vec![Class {
            init_method: 0,
            traits: vec![trait_(11, 2, 0, 1)], // getter -> info 1
        }],
        scripts: vec![Script {
            init_method: 0,
            traits: vec![
                trait_(12, 4, 0, 0), // class 0
                trait_(13, 5, 0, 1), // function -> info 1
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
