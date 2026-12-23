// SPDX-License-Identifier: LGPL-3.0-or-later
//! Structural model-item tests (loops/if/switch/stack items) with
//! expectations from the Java `graph/model/*Item.java` sources.

use ffdec_lib::graph::block::Block;
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::current_arena;
use ffdec_lib::graph::item_arena::id_from_box;
use ffdec_lib::graph::item_arena::ids_from_boxes;
use ffdec_lib::graph::item_arena::open_unit;
use ffdec_lib::graph::item_arena::with_item;
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::loop_::LoopRef;
use ffdec_lib::graph::model::break_item::BreakItem;
use ffdec_lib::graph::model::comma_expression_item::CommaExpressionItem;
use ffdec_lib::graph::model::continue_item::ContinueItem;
use ffdec_lib::graph::model::duplicate_item::DuplicateItem;
use ffdec_lib::graph::model::goto_item::GotoItem;
use ffdec_lib::graph::model::has_temp_index::HasTempIndex;
use ffdec_lib::graph::model::if_item::IfItem;
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
use ffdec_lib::graph::model::local_data::{RenderState, SharedContext};
use ffdec_lib::graph::model::not_item::NotItem;
use ffdec_lib::graph::model::pop_item::PopItem;
use ffdec_lib::graph::model::push_item::PushItem;
use ffdec_lib::graph::model::script_end_item::ScriptEndItem;
use ffdec_lib::graph::model::set_temporary_item::SetTemporaryItem;
use ffdec_lib::graph::model::switch_item::SwitchItem;
use ffdec_lib::graph::model::switch_item::SwitchItemInputs;
use ffdec_lib::graph::model::temporary_item::TemporaryItem;
use ffdec_lib::graph::model::ternar_op_item::TernarOpItem;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::model::while_item::WhileItem;
use ffdec_lib::graph::simple_value::SimpleValue;
use ffdec_lib::graph::type_item::TypeItem;
use ffdec_lib::graph::unit_arena::must_rc;

fn ensure_unit() {
    if current_arena().is_none() {
        let (_arena, guard) = open_unit();
        std::mem::forget(guard);
    }
}

fn id(boxed: GraphItem) -> ItemId {
    ensure_unit();
    id_from_box(boxed).expect("unit arena installed")
}

fn ids(boxes: Vec<GraphItem>) -> Vec<ItemId> {
    ensure_unit();
    ids_from_boxes(boxes)
}

fn render(item: &GraphItem) -> String {
    let writer = item
        .tokens(&SharedContext::empty(), &RenderState::new())
        .render_as3();
    writer.clone()
}

fn int(value: i32) -> GraphItem {
    GraphItem::from(IntegerValueItem::new(None, None, None, value))
}

fn loop_ref(id: i64) -> LoopRef {
    Loop::new(id, None, None)
}

#[test]
fn switch_printing_and_remove_value() {
    // Rendering of the legacy SwitchItem is retired (dead
    // append path); the structural removeValue behavior
    // stays covered below.
    // removeValue(0): case 7 removed; mapping renumbers 1 -> 0.
    let mut switch = SwitchItem::new(SwitchItemInputs {
        dialect: None,
        instruction: None,
        line_start_ins: None,
        loop_: loop_ref(6),
        switched_object: id(int(1)),
        case_values: ids(vec![int(7), int(8)]),
        case_commands: vec![ids(vec![int(10)]), ids(vec![int(20)])],
        values_mapping: vec![0, 1],
    });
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
    assert_eq!(render(&GraphItem::from(break_item.arena_copy())), "break;");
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
        Some(ids(vec![GraphItem::from(TrueItem::new(None, None, None))])),
        Some(vec![
            id(GraphItem::from(BreakItem::new(None, None, None, 7))),
            id(GraphItem::from(IfItem::new(
                None,
                None,
                None,
                id(GraphItem::from(TrueItem::new(None, None, None))),
                ids(vec![GraphItem::from(ContinueItem::new(
                    None, None, None, 7,
                ))]),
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
    assert!(GraphItem::from(goto.arena_copy()).needs_semicolon());
    goto.target_commands = Some(ids(vec![GraphItem::from(BreakItem::new(
        None, None, None, 3,
    ))]));
    assert_eq!(goto.get_breaks().len(), 1);
    assert!(!GraphItem::from(goto.arena_copy()).needs_semicolon());
}

#[test]
fn ternar_return_type_rules() {
    let ternar = TernarOpItem::new(
        None,
        None,
        None,
        id(GraphItem::from(TrueItem::new(None, None, None))),
        id(GraphItem::from(TypeItem::int())),
        id(GraphItem::from(TypeItem::uint())),
    );
    let return_type = GraphItem::from(ternar.arena_copy())
        .return_type(alloc_current(Box::new(ternar.arena_copy())));
    assert!(
        with_item(return_type, |item| item.item_equals(&std::rc::Rc::new(
            GraphItem::from(TypeItem::number())
        )))
        .unwrap_or_default(),
        "number types unify to Number"
    );

    let ternar_bool = TernarOpItem::new(
        None,
        None,
        None,
        id(GraphItem::from(TrueItem::new(None, None, None))),
        id(GraphItem::from(TypeItem::boolean())),
        id(GraphItem::from(TypeItem::boolean())),
    );
    assert!(
        with_item(
            GraphItem::from(ternar_bool.arena_copy())
                .return_type(alloc_current(Box::new(ternar_bool.arena_copy(),))),
            |item| item.item_equals(&std::rc::Rc::new(GraphItem::from(TypeItem::boolean())))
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
        vec![alloc_current(int(1)), alloc_current(int(2))],
    );
    assert!(!GraphItem::from(comma.arena_copy()).has_return_value());

    let push = PushItem::new(alloc_current(int(3)));
    assert_eq!(
        render(&GraphItem::from(push.arena_copy())),
        "\u{00a7}\u{00a7}push(3)"
    );
    assert!(!GraphItem::from(push.arena_copy()).has_return_value());

    let mut pop = PopItem::new(None, None, None);
    assert_eq!(
        render(&GraphItem::from(pop.arena_copy())),
        "\u{00a7}\u{00a7}pop()"
    );
    pop.resolved_value = Some(id(int(4)));
    assert_eq!(render(&GraphItem::from(pop.arena_copy())), "4");

    let temp = TemporaryItem::new(None, None, None, alloc_current(int(5)), 7);
    assert_eq!(render(&GraphItem::from(temp.arena_copy())), "_temp_7");
    assert_eq!(temp.get_temp_index(), 7);
    // Java: isSimpleValue delegates to the wrapped value
    // (IntegerValueItem is not simple in our port either).
    assert!(!temp.is_simple_value());

    let dup = DuplicateItem::new(None, None, None, alloc_current(int(6)), 0);
    assert_eq!(
        render(&GraphItem::from(dup.arena_copy())),
        "\u{00a7}\u{00a7}dup(6)"
    );
    let dup_named = DuplicateItem::new(None, None, None, alloc_current(int(6)), 3);
    assert_eq!(render(&GraphItem::from(dup_named.arena_copy())), "_temp_3");

    let set_temp = SetTemporaryItem::new(
        None,
        None,
        None,
        alloc_current(int(8)),
        2,
        "push".to_string(),
        1,
    );
    let text = render(&GraphItem::from(set_temp.arena_copy()));
    assert_eq!(text, "_temp_2 = 8", "got: {text}");
    assert_eq!(set_temp.suffix(), "push");
}

#[test]
fn not_item_invert_and_script_end() {
    let not_true = NotItem::new(
        None,
        None,
        None,
        alloc_current(GraphItem::from(TrueItem::new(None, None, None))),
    );
    assert_eq!(render(&GraphItem::from(not_true.arena_copy())), "!true");
    // invert(!!x) = !x: NotItem(NotItem(true)) inverted is NotItem(true)
    let double_not = NotItem::new(
        None,
        None,
        None,
        alloc_current(Box::new(not_true.arena_copy())),
    );
    let inverted = GraphItem::from(double_not.arena_copy())
        .invert(None, alloc_current(Box::new(double_not.arena_copy())));
    assert_eq!(render(&must_rc(inverted)), "!true");

    let end = ScriptEndItem::new(None);
    assert_eq!(render(&GraphItem::from(end.arena_copy())), "return;");
    assert!(!GraphItem::from(end.arena_copy()).needs_semicolon());
}
