// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice 6e-108 tests: ecma ObjectType/ArrayType/EcmaType
//! ports, EcmaValue object/array conversions, and the
//! getResult producers that consume them (This/Global/
//! NewObject/NewArray/GetProperty/Convert).

use std::collections::HashMap;
use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use ffdec_lib::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use ffdec_lib::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::name_value_pair::NameValuePair;
use ffdec_lib::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use ffdec_lib::flash::abc::avm2::model::new_object_avm2_item::NewObjectAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use ffdec_lib::flash::ecma::array_type::ArrayType;
use ffdec_lib::flash::ecma::object_type::ObjectType;
use ffdec_lib::flash::ecma::{EcmaType, ecma_type_of};
use ffdec_lib::graph::dotted_chain::DottedChain;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::callable::Callable;
use ffdec_lib::graph::simple_value::SimpleValue;
use ffdec_lib::graph::type_item::TypeItem;

#[test]
fn object_type_basics() {
    let mut object = ObjectType::new(HashMap::new());
    assert_eq!(object.display_string(), "[object Object]");
    assert_eq!(object.type_name(), "Object");
    assert_eq!(object.get_attribute("missing"), EcmaValue::Undefined);

    object.set_attribute("a".to_string(), EcmaValue::Number(1.5));
    assert_eq!(object.get_attribute("a"), EcmaValue::Number(1.5));
    let names: Vec<&String> = object.get_attribute_names().collect();
    assert_eq!(names, [&"a".to_string()]);

    assert_eq!(
        object.call_named("toString", &[]),
        Some(EcmaValue::Str("[object Object]".to_string()))
    );
    let value_of = object.call_named("valueOf", &[]);
    assert!(matches!(value_of, Some(EcmaValue::Number(n)) if n.is_nan()));
    assert_eq!(object.call_named("nope", &[]), Some(EcmaValue::Undefined));
    assert_eq!(object.call(&[]), Some(EcmaValue::Undefined));
}

#[test]
fn array_type_basics() {
    let array = ArrayType::new(vec![
        EcmaValue::Number(1.0),
        EcmaValue::Str("x".to_string()),
    ]);
    assert_eq!(array.values().len(), 2);
    assert_eq!(array.get_attribute("length"), EcmaValue::Number(2.0));
    assert_eq!(array.get_attribute("0"), EcmaValue::Number(1.0));
    assert_eq!(array.get_attribute("1"), EcmaValue::Str("x".to_string()));
    assert_eq!(array.get_attribute("5"), EcmaValue::Undefined);
    assert_eq!(array.get_attribute("01"), EcmaValue::Undefined);
    assert_eq!(array.display_string(), "1,x");
    assert_eq!(
        array.call_named("toString", &[]),
        Some(EcmaValue::Str("1,x".to_string()))
    );
}

#[test]
fn ecma_value_object_conversions() {
    let object = EcmaValue::Object(ObjectType::empty_object());
    assert!(object.to_boolean());
    assert_eq!(object.to_string_value(), "[object Object]");
    assert!(object.to_number().is_nan());
    assert!(!object.is_simple_value());

    let array = EcmaValue::Array(Rc::new(ArrayType::new(vec![EcmaValue::Number(5.0)])));
    assert!(array.to_boolean());
    assert_eq!(array.to_string_value(), "5");
    assert_eq!(array.to_number(), 5.0);
    assert!(!array.is_simple_value());
}

#[test]
fn ecma_type_of_and_get_property() {
    let object = EcmaValue::Object(ObjectType::empty_object());
    let array = EcmaValue::Array(Rc::new(ArrayType::new(vec![EcmaValue::Number(5.0)])));
    assert_eq!(ecma_type_of(None), EcmaType::Null);
    assert_eq!(ecma_type_of(Some(&EcmaValue::Null)), EcmaType::Null);
    assert_eq!(
        ecma_type_of(Some(&EcmaValue::Undefined)),
        EcmaType::Undefined
    );
    assert_eq!(ecma_type_of(Some(&object)), EcmaType::Object);
    assert_eq!(ecma_type_of(Some(&array)), EcmaType::Object);
    assert_eq!(
        ecma_type_of(Some(&EcmaValue::Str("s".to_string()))),
        EcmaType::Str
    );
    assert_eq!(
        ecma_type_of(Some(&EcmaValue::Bool(true))),
        EcmaType::Boolean
    );

    // EcmaType.getProperty: String.length only.
    let text = EcmaValue::Str("hello".to_string());
    assert_eq!(
        EcmaType::Str.get_property(Some(&text), "length"),
        Some(EcmaValue::Number(5.0))
    );
    assert_eq!(EcmaType::Str.get_property(Some(&text), "other"), None);
    assert_eq!(EcmaType::Number.get_property(Some(&text), "length"), None);
}

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn this_and_global_producers() {
    let chain = DottedChain::from_parts(&["com.example", "Foo"]);
    let basic = ThisAvm2Item::new(None, None, Some(chain), true, false);
    match basic.get_result() {
        Some(EcmaValue::Object(object)) => {
            assert_eq!(object.display_string(), "[object Foo]");
        }
        other => panic!("expected object result, got {other:?}"),
    }
    let plain = ThisAvm2Item::new(None, None, None, false, false);
    assert_eq!(plain.get_result(), None);

    let global = GlobalAvm2Item::new(None, None);
    match global.get_result() {
        Some(EcmaValue::Object(object)) => {
            assert_eq!(object.display_string(), "global");
        }
        other => panic!("expected object result, got {other:?}"),
    }
    assert_eq!(global.get_result_as_string(), "global");
}

#[test]
fn new_object_and_array_producers() {
    let pairs = vec![
        NameValuePair::new(
            ffdec_lib::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
                None, None, "a",
            ))),
            Some(ffdec_lib::graph::item_arena::alloc_current(int_item(7))),
        ),
        NameValuePair::new(
            ffdec_lib::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
                None, None, "b",
            ))),
            None,
        ),
    ];
    let new_object = NewObjectAvm2Item::new(
        None,
        None,
        pairs
            .into_iter()
            .map(|pair| ffdec_lib::graph::item_arena::alloc_current(Box::new(pair)))
            .collect(),
    );
    match new_object.get_result() {
        Some(EcmaValue::Object(object)) => {
            assert_eq!(object.get_attribute("a"), EcmaValue::Number(7.0));
            assert_eq!(object.get_attribute("b"), EcmaValue::Null);
        }
        other => panic!("expected object result, got {other:?}"),
    }

    let new_array = NewArrayAvm2Item::new(
        None,
        None,
        vec![
            ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
            ffdec_lib::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
                None, None, "x",
            ))),
        ],
    );
    match new_array.get_result() {
        Some(EcmaValue::Array(array)) => {
            assert_eq!(array.values().len(), 2);
            assert_eq!(array.get_attribute("length"), EcmaValue::Number(2.0));
        }
        other => panic!("expected array result, got {other:?}"),
    }

    // A null element result voids the whole array result.
    let plain_this = ThisAvm2Item::new(None, None, None, false, false);
    let holed = NewArrayAvm2Item::new(
        None,
        None,
        vec![
            ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
            ffdec_lib::graph::item_arena::alloc_current(Box::new(plain_this)),
        ],
    );
    assert_eq!(holed.get_result(), None);
}

#[test]
fn get_property_and_convert_string_results() {
    // String.length through EcmaType.getProperty.
    let object = StringAvm2Item::new(None, None, "hello");
    let property_name =
        FullMultinameAvm2Item::new_no_name(true, None, None, 0, Some("length".to_string()));
    let get_length = GetPropertyAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(object)),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(property_name)),
        None,
        None,
        false,
    );
    assert_eq!(get_length.get_result(), Some(EcmaValue::Number(5.0)));

    // Empty NewArray/NewObject property access is Undefined.
    let empty_array_prop = GetPropertyAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(NewArrayAvm2Item::new(
            None,
            None,
            Vec::new(),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
            None, None, "length",
        ))),
        None,
        None,
        false,
    );
    assert_eq!(empty_array_prop.get_result(), Some(EcmaValue::Undefined));

    // Convert to String never yields null (Java
    // value.getResultAsString()).
    let plain_this = ThisAvm2Item::new(None, None, None, false, false);
    let convert = ConvertAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(plain_this)),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(TypeItem::string())),
    );
    assert_eq!(
        convert.get_result(),
        Some(EcmaValue::Str("null".to_string()))
    );
}

#[test]
fn empty_object_array_singletons() {
    // Java EMPTY_OBJECT/EMPTY_ARRAY identity (6e-112).
    assert!(Rc::ptr_eq(
        &ObjectType::empty_object(),
        &ObjectType::empty_object()
    ));
    assert!(Rc::ptr_eq(
        &ArrayType::empty_array(),
        &ArrayType::empty_array()
    ));
}

#[test]
fn new_object_new_array_execute_empty() {
    use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions as op;
    use ffdec_lib::flash::abc::avm2::instructions::construction::new_array_ins::NewArrayIns;
    use ffdec_lib::flash::abc::avm2::instructions::construction::new_object_ins::NewObjectIns;
    use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;

    let constants = Avm2ConstantPool::new(Rc::new(crate::avm2_property_fixture::make_abc()));
    let mut lda = LocalDataArea::new();

    let ins0 = Avm2Instruction::new_with_code(0, op::NewObject, vec![0]);
    assert!(
        NewObjectIns
            .execute(&mut lda, &constants, &ins0)
            .expect("execute")
    );
    assert_eq!(lda.operand_stack.len(), 1);
    assert!(matches!(
        &lda.operand_stack[0],
        EcmaValue::Object(object) if Rc::ptr_eq(object, &ObjectType::empty_object())
    ));

    let ins2 = Avm2Instruction::new_with_code(0, op::NewObject, vec![2]);
    assert!(
        !NewObjectIns
            .execute(&mut lda, &constants, &ins2)
            .expect("execute")
    );
    assert_eq!(lda.operand_stack.len(), 1);

    let ins_array = Avm2Instruction::new_with_code(0, op::NewArray, vec![0]);
    assert!(
        NewArrayIns
            .execute(&mut lda, &constants, &ins_array)
            .expect("execute")
    );
    assert!(matches!(
        &lda.operand_stack[1],
        EcmaValue::Array(array) if Rc::ptr_eq(array, &ArrayType::empty_array())
    ));
}

#[test]
fn get_property_execute_empty_sentinels() {
    use ash_abc_core::constant_pool::Multiname;
    use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions as op;
    use ffdec_lib::flash::abc::avm2::instructions::ins_behavior::InsBehavior;
    use ffdec_lib::flash::abc::avm2::instructions::other::get_property_ins::GetPropertyIns;
    use ffdec_lib::flash::abc::avm2::local_data_area::LocalDataArea;

    let mut abc = crate::avm2_property_fixture::make_abc();
    abc.pool.multinames = vec![
        Multiname::QName { ns: 0, name: 0 },
        Multiname::MultinameL { ns_set: 1 },
    ];
    let constants = Avm2ConstantPool::new(Rc::new(abc));
    let ins = Avm2Instruction::new_with_code(0, op::GetProperty, vec![1]);

    // EMPTY_OBJECT -> Undefined.
    let mut lda = LocalDataArea::new();
    lda.operand_stack
        .push(EcmaValue::Object(ObjectType::empty_object()));
    lda.operand_stack
        .push(EcmaValue::Str("anything".to_string()));
    assert!(
        GetPropertyIns
            .execute(&mut lda, &constants, &ins)
            .expect("execute")
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Undefined]);

    // EMPTY_ARRAY "length" -> 0.
    let mut lda = LocalDataArea::new();
    lda.operand_stack
        .push(EcmaValue::Array(ArrayType::empty_array()));
    lda.operand_stack.push(EcmaValue::Str("length".to_string()));
    assert!(
        GetPropertyIns
            .execute(&mut lda, &constants, &ins)
            .expect("execute")
    );
    assert_eq!(lda.operand_stack, vec![EcmaValue::Number(0.0)]);

    // Non-empty object: Java returns true pushing nothing.
    let mut lda = LocalDataArea::new();
    lda.operand_stack
        .push(EcmaValue::Object(Rc::new(ObjectType::new(HashMap::new()))));
    lda.operand_stack.push(EcmaValue::Str("x".to_string()));
    assert!(
        GetPropertyIns
            .execute(&mut lda, &constants, &ins)
            .expect("execute")
    );
    assert!(lda.operand_stack.is_empty());
}
