// SPDX-License-Identifier: LGPL-3.0-or-later
//! Operations family arithmetic /
//! bitwise / shifts / unary / relational items.

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::as_type_avm2_item::AsTypeAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::bit_and_avm2_item::BitAndAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::bit_not_avm2_item::BitNotAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::delete_property_avm2_item::DeletePropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::divide_avm2_item::DivideAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::eq_avm2_item::EqAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::ge_avm2_item::GeAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::gt_avm2_item::GtAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::if_condition::IfCondition;
use ffdec_lib::flash::abc::avm2::model::operations::instance_of_avm2_item::InstanceOfAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::le_avm2_item::LeAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::lshift_avm2_item::LShiftAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::lt_avm2_item::LtAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::modulo_avm2_item::ModuloAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::multiply_avm2_item::MultiplyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::neg_avm2_item::NegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::pre_increment_avm2_item::PreIncrementAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::type_of_avm2_item::TypeOfAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::un_plus_avm2_item::UnPlusAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::urshift_avm2_item::URShiftAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

fn local_reg(reg: i32) -> Box<dyn GraphTargetItem> {
    Box::new(LocalRegAvm2Item::new(None, None, reg, None, None))
}

#[test]
fn arithmetic_results_and_printing() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let add = AddAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(local_reg(2)),
    );
    assert_eq!(render(&add, &local_data), "1 + _loc2_");
    let literal_add = AddAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
    );
    assert_eq!(literal_add.get_result(), Some(EcmaValue::Number(3.0)));

    let string_add = AddAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
            None,
            None,
            "x".to_string(),
        ))),
    );
    assert_eq!(
        string_add.get_result(),
        Some(EcmaValue::Str("1x".to_string()))
    );

    let subtract = SubtractAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(10)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(3)),
    );
    assert_eq!(subtract.get_result(), Some(EcmaValue::Number(7.0)));
    let multiply = MultiplyAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(3)),
    );
    assert_eq!(multiply.get_result(), Some(EcmaValue::Number(6.0)));
    let divide = DivideAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(0)),
    );
    assert_eq!(divide.get_result(), Some(EcmaValue::Number(f64::INFINITY)));
    let modulo = ModuloAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(10)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(3)),
    );
    assert_eq!(modulo.get_result(), Some(EcmaValue::Number(1.0)));
    let modulo_zero = ModuloAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(10)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(0)),
    );
    assert!(matches!(
        modulo_zero.get_result(),
        Some(EcmaValue::Number(n)) if n.is_nan()
    ));
}

#[test]
fn bitwise_and_shift_results() {
    let bit_and = BitAndAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(12)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(10)),
    );
    assert_eq!(bit_and.get_result(), Some(EcmaValue::Number(8.0)));

    let lshift = LShiftAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(3)),
    );
    assert_eq!(lshift.get_result(), Some(EcmaValue::Number(8.0)));

    let urshift = URShiftAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(-1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(28)),
    );
    // Java long >>>: -1L >>> 28 = 0xF_FFFF_FFFF.
    assert_eq!(
        urshift.get_result(),
        Some(EcmaValue::Number(68_719_476_735.0))
    );

    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let bit_not = BitNotAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(255)),
    );
    assert_eq!(render(&bit_not, &local_data), "~0xFF");
    assert_eq!(bit_not.get_result(), Some(EcmaValue::Number(-256.0)));
}

#[test]
fn unary_and_relational_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let neg = NegAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
    );
    assert_eq!(render(&neg, &local_data), "-5");
    assert_eq!(neg.get_result(), Some(EcmaValue::Number(-5.0)));

    let un_plus = UnPlusAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
    );
    assert_eq!(un_plus.get_result(), Some(EcmaValue::Number(5.0)));

    let type_of = TypeOfAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
            None,
            None,
            "x".to_string(),
        ))),
    );
    assert_eq!(
        type_of.get_result(),
        Some(EcmaValue::Str("string".to_string()))
    );

    let pre_increment = PreIncrementAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        None,
    );
    assert_eq!(render(&pre_increment, &local_data), "++_loc1_");

    let instance_of = InstanceOfAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(local_reg(2)),
    );
    assert_eq!(
        render(&instance_of, &local_data),
        "_loc1_ instanceof _loc2_"
    );
    let instance_type = instance_of.return_type(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(instance_of.arena_copy()),
    ));
    let bool_type_rc = ffdec_lib::graph::unit_arena::must_rc(instance_type);
    let bool_type = bool_type_rc
        .as_any()
        .downcast_ref::<TypeItem>()
        .expect("boolean type item");
    assert_eq!(bool_type.full_type_name.to_raw_string(), "Boolean");

    let as_type = AsTypeAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(0)),
    );
    let as_return = as_type.return_type(ffdec_lib::graph::item_arena::alloc_current(Box::new(
        as_type.arena_copy(),
    )));
    let as_type_item_rc = ffdec_lib::graph::unit_arena::must_rc(as_return);
    let as_type_item = as_type_item_rc
        .as_any()
        .downcast_ref::<TypeItem>()
        .expect("int type item");
    assert_eq!(as_type_item.full_type_name.to_raw_string(), "int");

    let delete_property = DeletePropertyAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(local_reg(1)),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            FullMultinameAvm2Item::new_no_name(true, None, None, 1, None),
        ))),
        false,
    );
    assert_eq!(
        render(&delete_property, &local_data),
        "delete _loc1_.myProp"
    );
}

#[test]
fn comparison_results_invert_and_if_definitions() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let eq = EqAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
    );
    assert_eq!(eq.get_result(), Some(EcmaValue::Bool(true)));
    assert_eq!(eq.get_if_definition(), 0x13);
    assert_eq!(eq.get_if_not_definition(), 0x14);
    let inverted = eq.invert(
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(eq.arena_copy())),
    );
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(inverted),
            &local_data
        ),
        "1 != 1"
    );

    let loose = EqAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
            None,
            None,
            "1".to_string(),
        ))),
    );
    assert_eq!(loose.get_result(), Some(EcmaValue::Bool(true)));

    let strict = StrictEqAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(StringAvm2Item::new(
            None,
            None,
            "1".to_string(),
        ))),
    );
    assert_eq!(strict.get_result(), Some(EcmaValue::Bool(false)));

    let lt = LtAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
    );
    assert_eq!(lt.get_result(), Some(EcmaValue::Bool(true)));
    let gt = GtAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
    );
    assert_eq!(gt.get_result(), Some(EcmaValue::Bool(true)));
    let le = LeAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
    );
    assert_eq!(le.get_result(), Some(EcmaValue::Bool(true)));
    let ge = GeAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
    );
    assert_eq!(ge.get_result(), Some(EcmaValue::Bool(false)));
    let ge_inverted = ge.invert(
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(ge.arena_copy())),
    );
    assert_eq!(
        ffdec_lib::graph::item_arena::with_item(ge_inverted, |item| item.get_result())
            .unwrap_or_default(),
        Some(EcmaValue::Bool(true))
    );
}

#[test]
fn binary_op_needed_sources_include_sides() {
    use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;

    let ins = Rc::new(Avm2Instruction::new_with_code(
        7,
        avm2_instructions::PushByte,
        vec![1],
    ));
    let left = IntegerValueAvm2Item::new(Some(ins), None, 1);
    let right = IntegerValueAvm2Item::new(None, None, 2);
    let add = AddAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(left)),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(right)),
    );
    let sources = add.get_needed_sources();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].pos, 0);
    // No sources anywhere: empty (Java admits null-src
    // entries; the port suppresses them).
    let bare = AddAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
    );
    assert!(bare.get_needed_sources().is_empty());
}
