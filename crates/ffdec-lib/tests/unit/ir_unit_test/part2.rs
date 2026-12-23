use super::*;
use ffdec_lib::graph::item_arena::alloc_current;

#[test]
fn ir_stack_dual_carry_push_auto_pop_ir() {
    //  foundation: flipped producers record IR
    // alongside the transitional old item; pop_ir returns
    // the recorded Rc (identity sharing), converts on
    // demand for unflipped pushes.
    use ffdec_lib::graph::translate_stack::TranslateStack;
    let ld = LocalDataParts::new();
    let mut stack = TranslateStack::new(None);
    stack.push_auto(
        alloc_current(Box::new(IntegerValueAvm2Item::new(None, None, 180))),
        &ld.shared,
        &ld.state,
        Dialect::As3,
    );
    let peeked = stack
        .peek_ir(&ld.shared, &ld.state, Dialect::As3)
        .expect("peeked ir");
    assert!(
        matches!(&peeked.kind, ExprKind::Lit(Lit::Int(180, f, true)) if f.as_ref() == "3 * 60"),
        "smart-format int: {:?}",
        peeked.kind
    );
    let popped = stack
        .pop_ir(&ld.shared, &ld.state, Dialect::As3)
        .expect("popped ir");
    assert!(Rc::ptr_eq(&peeked, &popped), "recorded IR shared by Rc");
    assert!(stack.pop().is_none());

    stack.push(alloc_current(Box::new(IntegerValueAvm2Item::new(
        None, None, 7,
    ))));
    let converted = stack
        .pop_ir(&ld.shared, &ld.state, Dialect::As3)
        .expect("converted on demand");
    assert!(matches!(
        converted.kind,
        ExprKind::Lit(Lit::Int(7, _, false))
    ));
}
