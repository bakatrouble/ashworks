// SPDX-License-Identifier: LGPL-3.0-or-later
//! Construct family, `Call`,
//! `NewFunction`, `NewArray`, `NewObject` (+
//! `NameValuePair`), return/throw exit items.

use std::collections::HashSet;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::model::call_avm2_item::CallAvm2Item;
use ffdec_lib::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::construct_avm2_item::ConstructAvm2Item;
use ffdec_lib::flash::abc::avm2::model::construct_prop_avm2_item::ConstructPropAvm2Item;
use ffdec_lib::flash::abc::avm2::model::construct_super_avm2_item::ConstructSuperAvm2Item;
use ffdec_lib::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::name_value_pair::NameValuePair;
use ffdec_lib::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use ffdec_lib::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use ffdec_lib::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use ffdec_lib::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use ffdec_lib::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::exit_item::is_exit_item;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};

fn full_name() -> Box<FullMultinameAvm2Item> {
    Box::new(FullMultinameAvm2Item::new_no_name(
        true, None, None, 1, None,
    ))
}

fn local_reg(reg: i32) -> Box<dyn GraphTargetItem> {
    Box::new(LocalRegAvm2Item::new(None, None, reg, None, None))
}

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn construct_family_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let construct = ConstructAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(full_name()),
        vec![ffdec_lib::graph::item_arena::alloc_current(int_item(1))],
    );
    assert_eq!(render(&construct, &local_data), "new myProp(1)");

    let call_object = CallPropertyAvm2Item::new(
        None,
        None,
        false,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(full_name()),
        Vec::new(),
        None,
        false,
    );
    let construct_call = ConstructAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(call_object)),
        Vec::new(),
    );
    assert_eq!(
        render(&construct_call, &local_data),
        "new (_loc1_.myProp())()"
    );

    let construct_prop = ConstructPropAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(full_name()),
        Vec::new(),
        None,
        false,
    );
    assert_eq!(render(&construct_prop, &local_data), "new _loc1_.myProp()");

    let construct_super = ConstructSuperAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(ThisAvm2Item::new(
            None, None, None, false, false,
        ))),
        vec![ffdec_lib::graph::item_arena::alloc_current(int_item(1))],
    );
    assert_eq!(render(&construct_super, &local_data), "super(1)");
    let construct_super_reg = ConstructSuperAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(2)),
        Vec::new(),
    );
    assert_eq!(render(&construct_super_reg, &local_data), "_loc2_.super()");
}

#[test]
fn call_and_new_function_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let call = CallAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(local_reg(3)),
        vec![ffdec_lib::graph::item_arena::alloc_current(int_item(2))],
    );
    assert_eq!(render(&call, &local_data), "_loc3_(2)");

    let new_function = NewFunctionAvm2Item::new(
        None,
        None,
        "foo".to_string(),
        "path".to_string(),
        false,
        -1,
        -1,
        abc_rc.clone(),
        7,
        None,
    );
    let rendered = render(&new_function, &local_data);
    assert!(rendered.contains("function foo()"), "got: {rendered}");
    assert!(!new_function.is_empty());

    let mut seen_data = make_local_data(&abc_rc);
    seen_data.seen_methods = HashSet::from([7]);
    assert_eq!(
        render(&new_function, &seen_data),
        "undefined /* recursive function reference (id=7) */"
    );

    let call_function = CallAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(NewFunctionAvm2Item::new(
            None,
            None,
            "bar".to_string(),
            "path".to_string(),
            false,
            -1,
            -1,
            abc_rc.clone(),
            8,
            None,
        ))),
        Vec::new(),
    );
    let rendered = render(&call_function, &local_data);
    assert!(rendered.starts_with("(function bar()"), "got: {rendered}");
}

#[test]
fn new_array_and_object_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let new_array = NewArrayAvm2Item::new(
        None,
        None,
        vec![
            ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
            ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
        ],
    );
    assert_eq!(render(&new_array, &local_data), "[1,2]");
    assert!(new_array.is_compile_time());
    assert!(!new_array.has_side_effect());

    let pair = NameValuePair::new(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
            None,
            None,
            "a".to_string(),
        ))),
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(1))),
    );
    let new_object = NewObjectAvm2Item::new(
        None,
        None,
        vec![ffdec_lib::graph::item_arena::alloc_current(Box::new(pair))],
    );
    assert_eq!(render(&new_object, &local_data), "{\"a\":1}");
    assert!(new_object.is_compile_time());
}

#[test]
fn return_and_throw_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let return_value = ReturnValueAvm2Item::new(
        None,
        None,
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(5))),
    );
    assert_eq!(render(&return_value, &local_data), "return 5");
    assert!(is_exit_item(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(return_value.arena_copy())
    )));
    assert!(return_value.has_side_effect());

    let return_void = ReturnVoidAvm2Item::new(None, None);
    assert_eq!(render(&return_void, &local_data), "return");
    assert!(is_exit_item(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(return_void.arena_copy())
    )));
    assert!(return_void.item_equals(&std::rc::Rc::new(
        Box::new(ReturnVoidAvm2Item::new(None, None)) as Box<dyn GraphTargetItem>
    )));

    let throw = ThrowAvm2Item::new(
        None,
        None,
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            StringAvm2Item::new(None, None, "x".to_string()),
        ))),
    );
    assert_eq!(render(&throw, &local_data), "throw \"x\"");
    assert!(is_exit_item(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(throw.arena_copy())
    )));
}

#[test]
fn new_function_prints_params_and_body() {
    use ash_abc_core::constant_pool::ConstantPool;
    use ash_abc_core::structured::{Abc, Method, MethodBody};
    use ffdec_lib::graph::model::local_data::LocalData;

    let method = |name: u32, ret: u32, params: Vec<u32>| Method {
        return_type: ret,
        params,
        name,
        flags: 0,
        optional: vec![],
        param_names: vec![],
    };
    let body = |method_index: u32, code: Vec<u8>| MethodBody {
        method: method_index,
        max_stack: 2,
        max_locals: 2,
        init_scope_depth: 1,
        max_scope_depth: 1,
        code,
        exceptions: vec![],
        traits: vec![],
    };
    // Inner function (method 1): pushbyte 5; returnvoid.
    let abc_rc = Rc::new(Abc {
        minor: 16,
        major: 46,
        pool: ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![b"".to_vec(), b"void".to_vec()],
            namespaces: vec![(0, 0)],
            ns_sets: vec![vec![0]],
            multinames: vec![],
        },
        methods: vec![method(0, 0, vec![]), method(0, 0, vec![0])],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![body(0, vec![0x47]), body(1, vec![0x24, 5, 0x47])],
    });
    let item = NewFunctionAvm2Item::new(
        None,
        None,
        "foo".to_string(),
        "test".to_string(),
        false,
        0,
        -1,
        abc_rc.clone(),
        1,
        None,
    );
    let mut local_data = LocalData::new();
    local_data.abc = Some(abc_rc);
    let writer = item.tokens(&local_data).render_as3();
    let text = writer.clone();
    assert!(text.contains("function foo("), "{text:?}");
    assert!(text.contains("param1"), "{text:?}");
    assert!(text.contains('5'), "{text:?}");
}

#[test]
fn construct_init_vector_skips_arguments() {
    use ffdec_lib::flash::abc::avm2::model::init_vector_avm2_item::InitVectorAvm2Item;
    use ffdec_lib::graph::type_item::TypeItem;

    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let object = Box::new(InitVectorAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(TypeItem::int())),
        vec![
            ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
            ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
        ],
    ));
    let construct = ConstructAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(object),
        vec![ffdec_lib::graph::item_arena::alloc_current(int_item(9))],
    );
    // Java early-out: object printed, argument list skipped.
    assert_eq!(render(&construct, &local_data), "new <int>[1,2]");
}

/// Nested-function render caching separates seen-method
/// contexts: the same outer item renders its nested
/// body inline with an empty seen set, and stubs the
/// nested reference when the nested method is seen.
#[test]
fn new_function_render_cache_separates_seen_contexts() {
    use ash_abc_core::structured::{Method, MethodBody};

    let mut abc = make_abc();
    abc.methods.resize(
        9,
        Method {
            return_type: 0,
            params: Vec::new(),
            name: 0,
            flags: 0,
            optional: Vec::new(),
            param_names: Vec::new(),
        },
    );
    let body = |method: u32, code: Vec<u8>| MethodBody {
        method,
        max_stack: 1,
        max_locals: 1,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code,
        exceptions: Vec::new(),
        traits: Vec::new(),
    };
    // Method 7: `newfunction 8; returnvoid`. Method 8: `returnvoid`.
    abc.bodies = vec![body(7, vec![0x40, 8, 0x47]), body(8, vec![0x47])];
    let abc_rc = Rc::new(abc);
    let item = NewFunctionAvm2Item::new(
        None,
        None,
        "outer".to_string(),
        "path".to_string(),
        false,
        -1,
        -1,
        abc_rc.clone(),
        7,
        None,
    );
    let plain = make_local_data(&abc_rc);
    let full = render(&item, &plain);
    assert!(full.contains("function outer"), "got: {full}");
    assert!(full.contains("function()"), "nested missing: {full}");

    let mut seen8 = make_local_data(&abc_rc);
    seen8.seen_methods = HashSet::from([8]);
    let stubbed = render(&item, &seen8);
    assert!(
        stubbed.contains("recursive function reference (id=8)"),
        "got: {stubbed}"
    );
    assert_ne!(full, stubbed);

    // Repeating the plain context renders identically
    // (converted nested body is shared, keyed by context).
    assert_eq!(render(&item, &plain), full);
}
