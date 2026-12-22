// SPDX-License-Identifier: LGPL-3.0-or-later
//! Structural model-item tests (loops/if/switch/stack items) with
//! expectations from the Java `graph/model/*Item.java` sources.

use ffdec_lib::graph::block::Block;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::model::break_item::BreakItem;
use ffdec_lib::graph::model::comma_expression_item::CommaExpressionItem;
use ffdec_lib::graph::model::continue_item::ContinueItem;
use ffdec_lib::graph::model::duplicate_item::DuplicateItem;
use ffdec_lib::graph::model::goto_item::GotoItem;
use ffdec_lib::graph::model::has_temp_index::HasTempIndex;
use ffdec_lib::graph::model::if_item::IfItem;
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::model::not_item::NotItem;
use ffdec_lib::graph::model::pop_item::PopItem;
use ffdec_lib::graph::model::push_item::PushItem;
use ffdec_lib::graph::model::script_end_item::ScriptEndItem;
use ffdec_lib::graph::model::set_temporary_item::SetTemporaryItem;
use ffdec_lib::graph::model::switch_item::SwitchItem;
use ffdec_lib::graph::model::temporary_item::TemporaryItem;
use ffdec_lib::graph::model::ternar_op_item::TernarOpItem;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::model::while_item::WhileItem;
use ffdec_lib::graph::simple_value::SimpleValue;
use ffdec_lib::graph::type_item::TypeItem;

fn ensure_unit() {
    if ffdec_lib::graph::item_arena::current_arena().is_none() {
        let (_arena, guard) = ffdec_lib::graph::item_arena::open_unit();
        std::mem::forget(guard);
    }
}

#[expect(
    clippy::expect_used,
    reason = "test helper: unit arena installed by ensure_unit above"
)]
fn id(boxed: Box<dyn GraphTargetItem>) -> ffdec_lib::graph::item_arena::ItemId {
    ensure_unit();
    ffdec_lib::graph::item_arena::id_from_box(boxed).expect("unit arena installed")
}

fn ids(boxes: Vec<Box<dyn GraphTargetItem>>) -> Vec<ffdec_lib::graph::item_arena::ItemId> {
    ensure_unit();
    ffdec_lib::graph::item_arena::ids_from_boxes(boxes)
}

fn render(item: &dyn GraphTargetItem) -> String {
    let writer = item.tokens(&LocalData::empty()).render_as3();
    writer.clone()
}

fn int(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueItem::new(None, None, None, value))
}

fn loop_ref(id: i64) -> ffdec_lib::graph::loop_::LoopRef {
    Loop::new(id, None, None)
}

#[test]
fn switch_printing_and_remove_value() {
    // Rendering of the legacy SwitchItem is retired (dead
    // append path); the structural removeValue behavior
    // stays covered below.
    // removeValue(0): case 7 removed; mapping renumbers 1 -> 0.
    let mut switch = SwitchItem::new(
        None,
        None,
        None,
        loop_ref(6),
        id(int(1)),
        ids(vec![int(7), int(8)]),
        vec![ids(vec![int(10)]), ids(vec![int(20)])],
        vec![0, 1],
    );
    switch.remove_value(0);
    assert_eq!(switch.case_values.len(), 1);
    assert_eq!(switch.values_mapping, vec![0]);
    assert_eq!(switch.case_commands.len(), 1);
}

#[test]
fn break_continue_print_without_nul_pass() {
    // Legacy WhileItem/ContinueItem rendering is retired
    // (dead append paths); BreakItem still prints plainly.
    let break_item = BreakItem::new(None, None, None, 1);
    assert_eq!(render(&break_item), "break");
    // Continue prints without a label suffix by default.
    let cont = ContinueItem::new(None, None, None, 9);
    assert!(!cont.label_required());
}
#[test]
fn block_collects_breaks_and_continues_recursively() {
    let while_item = WhileItem::new(
        None,
        None,
        None,
        loop_ref(7),
        Some(ids(vec![Box::new(TrueItem::new(None, None, None))])),
        Some(vec![
            id(Box::new(BreakItem::new(None, None, None, 7))),
            id(Box::new(IfItem::new(
                None,
                None,
                None,
                id(Box::new(TrueItem::new(None, None, None))),
                ids(vec![Box::new(ContinueItem::new(None, None, None, 7))]),
                Vec::new(),
            ))),
        ]),
    );
    assert_eq!(while_item.get_breaks().len(), 1);
    assert_eq!(while_item.get_continues().len(), 1);
    assert_eq!(while_item.get_continues()[0].loop_id, 7);
}

#[test]
fn goto_item_block_and_printing() {
    let mut goto = GotoItem::new(None, None, None, Some("lbl".to_string()));
    assert!(goto.needs_semicolon());
    goto.target_commands = Some(ids(vec![Box::new(BreakItem::new(None, None, None, 3))]));
    assert_eq!(goto.get_breaks().len(), 1);
    assert!(!goto.needs_semicolon());
}

#[test]
fn ternar_return_type_rules() {
    let ternar = TernarOpItem::new(
        None,
        None,
        None,
        id(Box::new(TrueItem::new(None, None, None))),
        id(Box::new(TypeItem::int())),
        id(Box::new(TypeItem::uint())),
    );
    let return_type = ternar.return_type(ffdec_lib::graph::item_arena::alloc_current(Box::new(
        ternar.arena_copy(),
    )));
    assert!(
        ffdec_lib::graph::item_arena::with_item(return_type, |item| item.item_equals(
            &std::rc::Rc::new(Box::new(TypeItem::number()) as Box<dyn GraphTargetItem>)
        ))
        .unwrap_or_default(),
        "number types unify to Number"
    );

    let ternar_bool = TernarOpItem::new(
        None,
        None,
        None,
        id(Box::new(TrueItem::new(None, None, None))),
        id(Box::new(TypeItem::boolean())),
        id(Box::new(TypeItem::boolean())),
    );
    assert!(
        ffdec_lib::graph::item_arena::with_item(
            ternar_bool.return_type(ffdec_lib::graph::item_arena::alloc_current(Box::new(
                ternar_bool.arena_copy(),
            ))),
            |item| item.item_equals(&std::rc::Rc::new(
                Box::new(TypeItem::boolean()) as Box<dyn GraphTargetItem>
            ))
        )
        .unwrap_or_default()
    );
}

#[test]
fn comma_push_pop_temp_items() {
    let comma = CommaExpressionItem::new(
        None,
        None,
        None,
        vec![
            ffdec_lib::graph::item_arena::alloc_current(int(1)),
            ffdec_lib::graph::item_arena::alloc_current(int(2)),
        ],
    );
    assert!(!comma.has_return_value());

    let push = PushItem::new(ffdec_lib::graph::item_arena::alloc_current(int(3)));
    assert_eq!(render(&push), "\u{00a7}\u{00a7}push(3)");
    assert!(!push.has_return_value());

    let mut pop = PopItem::new(None, None, None);
    assert_eq!(render(&pop), "\u{00a7}\u{00a7}pop()");
    pop.resolved_value = Some(id(int(4)));
    assert_eq!(render(&pop), "4");

    let temp = TemporaryItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int(5)),
        7,
    );
    assert_eq!(render(&temp), "_temp_7");
    assert_eq!(temp.get_temp_index(), 7);
    // Java: isSimpleValue delegates to the wrapped value
    // (IntegerValueItem is not simple in our port either).
    assert!(!temp.is_simple_value());

    let dup = DuplicateItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int(6)),
        0,
    );
    assert_eq!(render(&dup), "\u{00a7}\u{00a7}dup(6)");
    let dup_named = DuplicateItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int(6)),
        3,
    );
    assert_eq!(render(&dup_named), "_temp_3");

    let set_temp = SetTemporaryItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int(8)),
        2,
        "push".to_string(),
        1,
    );
    let text = render(&set_temp);
    assert_eq!(text, "_temp_2 = 8", "got: {text}");
    assert_eq!(set_temp.suffix(), "push");
}

#[test]
fn not_item_invert_and_script_end() {
    let not_true = NotItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(TrueItem::new(None, None, None))),
    );
    assert_eq!(render(&not_true), "!true");
    // invert(!!x) = !x: NotItem(NotItem(true)) inverted is NotItem(true)
    let double_not = NotItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(not_true.arena_copy())),
    );
    let inverted = GraphTargetItem::invert(
        &double_not,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(double_not.arena_copy())),
    );
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(inverted)),
        "!true"
    );

    let end = ScriptEndItem::new(None);
    assert_eq!(render(&end), "return;");
    assert!(!end.needs_semicolon());
}
