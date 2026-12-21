use super::*;

#[test]
fn as2_string_comparison_ops() {
    let string_eq = StringEqActionItem::new(
        None,
        None,
        Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "a".to_string(),
        ))),
        Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "a".to_string(),
        ))),
    );
    assert_eq!(string_eq.get_result(), Some(EcmaValue::Bool(true)));
    assert!(!string_eq.is_compile_time());
    let inverted = string_eq.invert_item();
    assert_eq!(render(inverted.as_ref()), "\"a\" ne \"a\"");

    let string_lt = StringLtActionItem::new(
        None,
        None,
        Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "a".to_string(),
        ))),
        Box::new(DirectValueActionItem::new_value(PushValue::Str(
            "b".to_string(),
        ))),
    );
    assert_eq!(string_lt.get_result(), Some(EcmaValue::Bool(true)));

    let string_ne = StringNeActionItem::new(None, None, int_value(1), int_value(2));
    assert_eq!(string_ne.get_result(), None);

    let in_item = InActionItem::new(None, None, int_value(1), int_value(2));
    assert_eq!(in_item.get_result(), None);
    assert_eq!(in_item.get_operator(), "in");
    assert!(in_item.get_operator_instruction().is_empty());

    let instance_of = InstanceOfActionItem::new(None, None, int_value(1), int_value(2));
    assert_eq!(instance_of.get_operator(), "instanceof");
    assert_eq!(instance_of.get_operator_instruction().len(), 1);
}
