use ash_ast::as2::ast::BinaryOperator;

use super::*;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::unit_arena::must_rc;

#[test]
fn as2_string_comparison_ops() {
    let string_eq = StringEqActionItem::new(
        None,
        None,
        alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "a".to_string(),
        )))),
        alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "a".to_string(),
        )))),
    );
    assert_eq!(
        GraphItem::from(string_eq.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );
    assert!(!GraphItem::from(string_eq.arena_copy()).is_compile_time());
    let inverted = string_eq.invert_item();
    assert_eq!(render(&inverted), "\"a\" ne \"a\"");

    let string_lt = StringLtActionItem::new(
        None,
        None,
        alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "a".to_string(),
        )))),
        alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "b".to_string(),
        )))),
    );
    assert_eq!(
        GraphItem::from(string_lt.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );

    let string_ne = StringNeActionItem::new(
        None,
        None,
        alloc_current(int_value(1)),
        alloc_current(int_value(2)),
    );
    assert_eq!(GraphItem::from(string_ne.arena_copy()).get_result(), None);

    let in_item = InActionItem::new(
        None,
        None,
        alloc_current(int_value(1)),
        alloc_current(int_value(2)),
    );
    assert_eq!(GraphItem::from(in_item.arena_copy()).get_result(), None);
    assert_eq!(in_item.get_operator(), BinaryOperator::In);
    assert!(in_item.get_operator_instruction().is_empty());

    let instance_of = InstanceOfActionItem::new(
        None,
        None,
        alloc_current(int_value(1)),
        alloc_current(int_value(2)),
    );
    assert_eq!(instance_of.get_operator(), BinaryOperator::InstanceOf);
    assert_eq!(instance_of.get_operator_instruction().len(), 1);
}

#[test]
fn as2_equality_ops_results() {
    let eq_v2 = EqActionItem::new(
        None,
        None,
        alloc_current(int_value(1)),
        alloc_current(int_value(1)),
        true,
    );
    assert_eq!(
        GraphItem::from(eq_v2.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );
    let inverted = eq_v2.invert_item();
    assert_eq!(render(&must_rc(inverted)), "1 != 1");

    let eq_str = EqActionItem::new(
        None,
        None,
        alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "1".to_string(),
        )))),
        alloc_current(int_value(1)),
        true,
    );
    assert_eq!(
        GraphItem::from(eq_str.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );

    let neq = NeqActionItem::new(
        None,
        None,
        alloc_current(int_value(1)),
        alloc_current(int_value(2)),
        true,
    );
    assert_eq!(
        GraphItem::from(neq.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );

    let strict = StrictEqActionItem::new(
        None,
        None,
        alloc_current(int_value(1)),
        alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "1".to_string(),
        )))),
    );
    assert_eq!(
        GraphItem::from(strict.arena_copy()).get_result(),
        Some(EcmaValue::Bool(false))
    );
    let inverted = strict.invert_item();
    assert_eq!(render(&must_rc(inverted)), "1 !== \"1\"");
}

#[test]
fn as2_relational_ops_results_and_invert() {
    let lt = LtActionItem::new(
        None,
        None,
        alloc_current(int_value(1)),
        alloc_current(int_value(2)),
        true,
    );
    assert_eq!(
        GraphItem::from(lt.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );
    let inverted = LogicalOpItem::invert(&lt, None, alloc_current(Box::new(lt.arena_copy())));
    assert_eq!(render(&must_rc(inverted)), "1 >= 2");

    let lt_undefined = LtActionItem::new(
        None,
        None,
        alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "x".to_string(),
        )))),
        alloc_current(int_value(1)),
        true,
    );
    assert_eq!(
        GraphItem::from(lt_undefined.arena_copy()).get_result(),
        Some(EcmaValue::Undefined)
    );

    let gt = GtActionItem::new(
        None,
        None,
        alloc_current(int_value(2)),
        alloc_current(int_value(1)),
    );
    assert_eq!(
        GraphItem::from(gt.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );
    let le = LeActionItem::new(
        None,
        None,
        alloc_current(int_value(1)),
        alloc_current(int_value(1)),
    );
    assert_eq!(
        GraphItem::from(le.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );
    let ge = GeActionItem::new(
        None,
        None,
        alloc_current(int_value(2)),
        alloc_current(int_value(1)),
        false,
    );
    assert_eq!(
        GraphItem::from(ge.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );
}
