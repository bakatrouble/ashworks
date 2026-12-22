use super::*;

#[test]
fn as2_string_comparison_ops() {
    let string_eq = StringEqActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Str("a".to_string()),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Str("a".to_string()),
        ))),
    );
    assert_eq!(string_eq.get_result(), Some(EcmaValue::Bool(true)));
    assert!(!string_eq.is_compile_time());
    let inverted = string_eq.invert_item();
    assert_eq!(render(inverted.as_ref()), "\"a\" ne \"a\"");

    let string_lt = StringLtActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Str("a".to_string()),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Str("b".to_string()),
        ))),
    );
    assert_eq!(string_lt.get_result(), Some(EcmaValue::Bool(true)));

    let string_ne = StringNeActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_value(2)),
    );
    assert_eq!(string_ne.get_result(), None);

    let in_item = InActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_value(2)),
    );
    assert_eq!(in_item.get_result(), None);
    assert_eq!(in_item.get_operator(), "in");
    assert!(in_item.get_operator_instruction().is_empty());

    let instance_of = InstanceOfActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_value(2)),
    );
    assert_eq!(instance_of.get_operator(), "instanceof");
    assert_eq!(instance_of.get_operator_instruction().len(), 1);
}

#[test]
fn as2_equality_ops_results() {
    let eq_v2 = EqActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        true,
    );
    assert_eq!(eq_v2.get_result(), Some(EcmaValue::Bool(true)));
    let inverted = eq_v2.invert_item();
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(inverted)),
        "1 != 1"
    );

    let eq_str = EqActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Str("1".to_string()),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        true,
    );
    assert_eq!(eq_str.get_result(), Some(EcmaValue::Bool(true)));

    let neq = NeqActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_value(2)),
        true,
    );
    assert_eq!(neq.get_result(), Some(EcmaValue::Bool(true)));

    let strict = StrictEqActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Str("1".to_string()),
        ))),
    );
    assert_eq!(strict.get_result(), Some(EcmaValue::Bool(false)));
    let inverted = strict.invert_item();
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(inverted)),
        "1 !== \"1\""
    );
}

#[test]
fn as2_relational_ops_results_and_invert() {
    let lt = LtActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_value(2)),
        true,
    );
    assert_eq!(lt.get_result(), Some(EcmaValue::Bool(true)));
    let inverted = LogicalOpItem::invert(
        &lt,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(lt.arena_copy())),
    );
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(inverted)),
        "1 >= 2"
    );

    let lt_undefined = LtActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
            PushValue::Str("x".to_string()),
        ))),
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        true,
    );
    assert_eq!(lt_undefined.get_result(), Some(EcmaValue::Undefined));

    let gt = GtActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(2)),
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
    );
    assert_eq!(gt.get_result(), Some(EcmaValue::Bool(true)));
    let le = LeActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
    );
    assert_eq!(le.get_result(), Some(EcmaValue::Bool(true)));
    let ge = GeActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_value(2)),
        ffdec_lib::graph::item_arena::alloc_current(int_value(1)),
        false,
    );
    assert_eq!(ge.get_result(), Some(EcmaValue::Bool(true)));
}
