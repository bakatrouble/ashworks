// SPDX-License-Identifier: LGPL-3.0-or-later
//! Construct family, `Call`,
//! `NewFunction`, `NewArray`, `NewObject` (+
//! `NameValuePair`), return/throw exit items.

use ffdec_lib::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2ItemArgs;
use ffdec_lib::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2ItemArgs;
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
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::model::exit_item::is_exit_item;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};
use ffdec_lib::graph::item_arena::alloc_current;

/// Wrap a concrete item value as a `GraphItem`.
fn boxed(item: impl Into<GraphItem>) -> GraphItem {
    item.into()
}

fn full_name() -> Box<FullMultinameAvm2Item> {
    Box::new(FullMultinameAvm2Item::new_no_name(
        true, None, None, 1, None,
    ))
}

fn local_reg(reg: i32) -> GraphItem {
    boxed(LocalRegAvm2Item::new(None, None, reg, None, None))
}

fn int_item(value: i32) -> GraphItem {
    boxed(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn construct_family_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let construct = ConstructAvm2Item::new(
        None,
        None,
        alloc_current(full_name()),
        vec![alloc_current(int_item(1))],
    );
    assert_eq!(
        render(&boxed(construct.arena_copy()), &local_data),
        "new myProp(1)"
    );
    let call_object = CallPropertyAvm2Item::new(CallPropertyAvm2ItemArgs {
        instruction: None,
        line_start_ins: None,
        is_void: false,
        receiver: alloc_current(local_reg(1)),
        property_name: alloc_current(full_name()),
        arguments: Vec::new(),
        type_item: None,
        is_static: false,
    });
    let construct_call =
        ConstructAvm2Item::new(None, None, alloc_current(boxed(call_object)), Vec::new());
    assert_eq!(
        render(&boxed(construct_call.arena_copy()), &local_data),
        "new (_loc1_.myProp())()"
    );

    let construct_prop = ConstructPropAvm2Item::new(
        None,
        None,
        alloc_current(local_reg(1)),
        alloc_current(full_name()),
        Vec::new(),
        None,
        false,
    );
    assert_eq!(
        render(&boxed(construct_prop.arena_copy()), &local_data),
        "new _loc1_.myProp()"
    );

    let construct_super = ConstructSuperAvm2Item::new(
        None,
        None,
        alloc_current(boxed(ThisAvm2Item::new(None, None, None, false, false))),
        vec![alloc_current(int_item(1))],
    );
    assert_eq!(
        render(&boxed(construct_super.arena_copy()), &local_data),
        "super(1)"
    );
    let construct_super_reg =
        ConstructSuperAvm2Item::new(None, None, alloc_current(local_reg(2)), Vec::new());
    assert_eq!(
        render(&boxed(construct_super_reg.arena_copy()), &local_data),
        "_loc2_.super()"
    );
}

#[test]
fn call_and_new_function_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let call = CallAvm2Item::new(
        None,
        None,
        alloc_current(local_reg(1)),
        alloc_current(local_reg(3)),
        vec![alloc_current(int_item(2))],
    );
    assert_eq!(render(&boxed(call.arena_copy()), &local_data), "_loc3_(2)");

    let new_function = NewFunctionAvm2Item::new(NewFunctionAvm2ItemArgs {
        instruction: None,
        line_start_ins: None,
        function_name: "foo".to_string(),
        path: "path".to_string(),
        is_static: false,
        script_index: -1,
        class_index: -1,
        abc: abc_rc.clone(),
        method_index: 7,
        scope_stack: None,
    });
    let rendered = render(&boxed(new_function.arena_copy()), &local_data);
    assert!(rendered.contains("function foo()"), "got: {rendered}");
    assert!(!boxed(new_function.arena_copy()).is_empty());
    let mut seen_data = make_local_data(&abc_rc);
    seen_data.state.seen_methods = HashSet::from([7]);
    assert_eq!(
        render(&boxed(new_function.arena_copy()), &seen_data),
        "undefined /* recursive function reference (id=7) */"
    );

    let call_function = CallAvm2Item::new(
        None,
        None,
        alloc_current(local_reg(1)),
        alloc_current(boxed(NewFunctionAvm2Item::new(NewFunctionAvm2ItemArgs {
            instruction: None,
            line_start_ins: None,
            function_name: "bar".to_string(),
            path: "path".to_string(),
            is_static: false,
            script_index: -1,
            class_index: -1,
            abc: abc_rc.clone(),
            method_index: 8,
            scope_stack: None,
        }))),
        Vec::new(),
    );
    let rendered = render(&boxed(call_function.arena_copy()), &local_data);
    assert!(rendered.starts_with("(function bar()"), "got: {rendered}");
}

#[test]
fn new_array_and_object_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let new_array = NewArrayAvm2Item::new(
        None,
        None,
        vec![alloc_current(int_item(1)), alloc_current(int_item(2))],
    );
    assert_eq!(
        render(&boxed(new_array.arena_copy()), &local_data),
        "[1, 2]"
    );
    assert!(boxed(new_array.arena_copy()).is_compile_time());
    assert!(!boxed(new_array.arena_copy()).has_side_effect());

    let pair = NameValuePair::new(
        alloc_current(boxed(StringAvm2Item::new(None, None, "a".to_string()))),
        Some(alloc_current(int_item(1))),
    );
    let new_object = NewObjectAvm2Item::new(None, None, vec![alloc_current(boxed(pair))]);
    assert_eq!(
        render(&boxed(new_object.arena_copy()), &local_data),
        "{\"a\": 1}"
    );
    assert!(boxed(new_object.arena_copy()).is_compile_time());
}

#[test]
fn return_and_throw_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let return_value = ReturnValueAvm2Item::new(None, None, Some(alloc_current(int_item(5))));
    assert_eq!(
        render(&boxed(return_value.arena_copy()), &local_data),
        "return 5;"
    );
    assert!(is_exit_item(alloc_current(boxed(
        return_value.arena_copy()
    ))));
    assert!(boxed(return_value.arena_copy()).has_side_effect());

    let return_void = ReturnVoidAvm2Item::new(None, None);
    assert_eq!(
        render(&boxed(return_void.arena_copy()), &local_data),
        "return;"
    );
    assert!(is_exit_item(alloc_current(boxed(return_void.arena_copy()))));
    assert!(
        boxed(return_void.arena_copy())
            .item_equals(&Rc::new(boxed(ReturnVoidAvm2Item::new(None, None))))
    );

    let throw = ThrowAvm2Item::new(
        None,
        None,
        Some(alloc_current(boxed(StringAvm2Item::new(
            None,
            None,
            "x".to_string(),
        )))),
    );
    assert_eq!(
        render(&boxed(throw.arena_copy()), &local_data),
        "throw \"x\";"
    );
    assert!(is_exit_item(alloc_current(boxed(throw.arena_copy()))));
}

#[test]
fn new_function_prints_params_and_body() {
    use ash_abc_core::constant_pool::ConstantPool;
    use ash_abc_core::structured::{Abc, Method, MethodBody};
    use ffdec_lib::graph::model::local_data::LocalDataParts;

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
    let item = NewFunctionAvm2Item::new(NewFunctionAvm2ItemArgs {
        instruction: None,
        line_start_ins: None,
        function_name: "foo".to_string(),
        path: "test".to_string(),
        is_static: false,
        script_index: 0,
        class_index: -1,
        abc: abc_rc.clone(),
        method_index: 1,
        scope_stack: None,
    });
    let mut data = LocalDataParts::new();
    data.shared.abc = Some(abc_rc);
    let writer = boxed(item.arena_copy()).tokens(&data.shared, &data.state);
    let text = writer.render_as3();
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
        alloc_current(boxed(TypeItem::int())),
        vec![alloc_current(int_item(1)), alloc_current(int_item(2))],
    ));
    let construct = ConstructAvm2Item::new(
        None,
        None,
        alloc_current(object),
        vec![alloc_current(int_item(9))],
    );
    // Java early-out: object printed, argument list skipped.
    assert_eq!(
        render(&boxed(construct.arena_copy()), &local_data),
        "new new <int>[1, 2]()"
    );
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
    let item = NewFunctionAvm2Item::new(NewFunctionAvm2ItemArgs {
        instruction: None,
        line_start_ins: None,
        function_name: "outer".to_string(),
        path: "path".to_string(),
        is_static: false,
        script_index: -1,
        class_index: -1,
        abc: abc_rc.clone(),
        method_index: 7,
        scope_stack: None,
    });
    let plain = make_local_data(&abc_rc);
    let full = render(&boxed(item.arena_copy()), &plain);
    assert!(full.contains("function outer"), "got: {full}");
    assert!(full.contains("function()"), "nested missing: {full}");

    let mut seen8 = make_local_data(&abc_rc);
    seen8.state.seen_methods = HashSet::from([8]);
    let stubbed = render(&boxed(item.arena_copy()), &seen8);
    assert!(
        stubbed.contains("recursive function reference (id=8)"),
        "got: {stubbed}"
    );
    assert_ne!(full, stubbed);

    // Repeating the plain context renders identically
    // (converted nested body is shared, keyed by context).
    assert_eq!(render(&boxed(item.arena_copy()), &plain), full);
}
