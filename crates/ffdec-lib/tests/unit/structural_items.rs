// SPDX-License-Identifier: LGPL-3.0-or-later
//! Structural model-item tests (loops/if/switch/stack items) with
//! expectations from the Java `graph/model/*Item.java` sources.

use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::graph::block::Block;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::model::break_item::BreakItem;
use ffdec_lib::graph::model::comma_expression_item::CommaExpressionItem;
use ffdec_lib::graph::model::continue_item::ContinueItem;
use ffdec_lib::graph::model::default_item::DefaultItem;
use ffdec_lib::graph::model::dowhile_item::DoWhileItem;
use ffdec_lib::graph::model::duplicate_item::DuplicateItem;
use ffdec_lib::graph::model::false_item::FalseItem;
use ffdec_lib::graph::model::for_item::ForItem;
use ffdec_lib::graph::model::goto_item::GotoItem;
use ffdec_lib::graph::model::has_temp_index::HasTempIndex;
use ffdec_lib::graph::model::if_item::IfItem;
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::model::loop_item::LoopItem;
use ffdec_lib::graph::model::not_item::NotItem;
use ffdec_lib::graph::model::pop_item::PopItem;
use ffdec_lib::graph::model::push_item::PushItem;
use ffdec_lib::graph::model::script_end_item::ScriptEndItem;
use ffdec_lib::graph::model::set_temporary_item::SetTemporaryItem;
use ffdec_lib::graph::model::switch_item::SwitchItem;
use ffdec_lib::graph::model::temporary_item::TemporaryItem;
use ffdec_lib::graph::model::ternar_op_item::TernarOpItem;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::model::universal_loop_item::UniversalLoopItem;
use ffdec_lib::graph::model::while_item::WhileItem;
use ffdec_lib::graph::simple_value::SimpleValue;
use ffdec_lib::graph::type_item::TypeItem;

fn render(item: &dyn GraphTargetItem) -> String {
    let mut writer = GraphTextWriter::new();
    item.append_to(&mut writer, &LocalData::empty());
    writer.into_string()
}

fn int(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueItem::new(None, None, None, value))
}

fn loop_ref(id: i64) -> ffdec_lib::graph::loop_::LoopRef {
    Loop::new(id, None, None)
}

#[test]
fn while_and_do_while_printing() {
    let while_item = WhileItem::new(
        None,
        None,
        None,
        loop_ref(1),
        Some(vec![Box::new(TrueItem::new(None, None, None))]),
        Some(vec![int(42)]),
    );
    let text = render(&while_item);
    assert!(text.starts_with("while(true)"), "got: {text}");
    assert!(text.contains("42;"), "got: {text}");
    assert!(while_item.has_base_body());
    assert_eq!(while_item.get_breaks().len(), 0);

    let do_while = DoWhileItem::new(
        None,
        None,
        None,
        loop_ref(2),
        Some(vec![int(1)]),
        Some(vec![Box::new(TrueItem::new(None, None, None))]),
    );
    let text = render(&do_while);
    assert!(text.starts_with("do"), "got: {text}");
    assert!(text.contains("while(true)"), "got: {text}");
}

#[test]
fn for_and_universal_printing() {
    let for_item = ForItem::new(
        None,
        None,
        None,
        loop_ref(3),
        Some(vec![int(0)]),
        Box::new(TrueItem::new(None, None, None)),
        None,
        Some(vec![int(9)]),
    );
    let text = render(&for_item);
    assert!(text.starts_with("for(0; true; )"), "got: {text}");
    assert!(text.contains("9;"), "got: {text}");

    let universal = UniversalLoopItem::new(None, None, None, loop_ref(4), Some(vec![int(5)]));
    let text = render(&universal);
    assert!(text.starts_with("while(true)"), "got: {text}");
}

#[test]
fn if_item_inverts_when_true_empty() {
    // Java: onTrue empty, onFalse non-empty -> invert expression,
    // swap branches. FalseItem inverted is TrueItem.
    let if_item = IfItem::new(
        None,
        None,
        None,
        Box::new(FalseItem::new(None, None, None)),
        Vec::new(),
        vec![int(42)],
    );
    let text = render(&if_item);
    assert!(text.starts_with("if(true)"), "got: {text}");
    assert!(text.contains("42;"), "got: {text}");
    assert!(!text.contains("else"), "got: {text}");

    // Plain if/else.
    let if_else = IfItem::new(
        None,
        None,
        None,
        Box::new(TrueItem::new(None, None, None)),
        vec![int(1)],
        vec![int(2)],
    );
    let text = render(&if_else);
    assert!(text.starts_with("if(true)"), "got: {text}");
    assert!(text.contains("else"), "got: {text}");
    assert!(text.contains("2;"), "got: {text}");
}

#[test]
fn switch_printing_and_remove_value() {
    let switch = SwitchItem::new(
        None,
        None,
        None,
        loop_ref(5),
        int(1),
        vec![int(7), Box::new(DefaultItem::new(None))],
        vec![
            vec![Box::new(BreakItem::new(None, None, None, 5))],
            Vec::new(),
        ],
        vec![0, 1],
    );
    let text = render(&switch);
    assert!(text.contains("switch(1)"), "got: {text}");
    assert!(text.contains("case 7:"), "got: {text}");
    assert!(text.contains("default:"), "got: {text}");
    assert!(text.contains("break;"), "got: {text}");
    assert_eq!(switch.get_breaks().len(), 1);

    // removeValue(0): case 7 removed; mapping renumbers 1 -> 0.
    let mut switch = SwitchItem::new(
        None,
        None,
        None,
        loop_ref(6),
        int(1),
        vec![int(7), int(8)],
        vec![vec![int(10)], vec![int(20)]],
        vec![0, 1],
    );
    switch.remove_value(0);
    assert_eq!(switch.case_values.len(), 1);
    assert_eq!(switch.values_mapping, vec![0]);
    assert_eq!(switch.case_commands.len(), 1);
}

#[test]
fn break_continue_nul_writer_labels() {
    // Java measuring pass: break to an outer loop marks the outer
    // loop entry used; the label then prints on the outer loop.
    let break_outer = Box::new(BreakItem::new(None, None, None, 1));
    let inner = WhileItem::new(
        None,
        None,
        None,
        loop_ref(2),
        Some(vec![Box::new(TrueItem::new(None, None, None))]),
        Some(vec![break_outer]),
    );
    let outer = WhileItem::new(
        None,
        None,
        None,
        loop_ref(1),
        Some(vec![Box::new(TrueItem::new(None, None, None))]),
        Some(vec![Box::new(inner)]),
    );
    let mut nul = GraphTextWriter::nul_writer();
    outer.append_to(&mut nul, &LocalData::empty());
    assert!(outer.label_used(), "outer loop must be marked used");
    assert_eq!(nul.as_str(), "", "nul writer discards text");
    assert!(nul.get_length() > 0);
    let text = render(&outer);
    assert!(text.starts_with("loop1:"), "got: {text}");
    assert!(text.contains("break loop1"), "got: {text}");

    // Continue to the current loop needs no label.
    let cont = ContinueItem::new(None, None, None, 9);
    assert_eq!(render(&cont), "continue");
    let mut nul = GraphTextWriter::nul_writer();
    nul.start_loop(9, ffdec_lib::flash::helpers::loop_with_type::LOOP_TYPE_LOOP);
    cont.append_to(&mut nul, &LocalData::empty());
    assert!(!cont.label_required());
}

#[test]
fn block_collects_breaks_and_continues_recursively() {
    let while_item = WhileItem::new(
        None,
        None,
        None,
        loop_ref(7),
        Some(vec![Box::new(TrueItem::new(None, None, None))]),
        Some(vec![
            Box::new(BreakItem::new(None, None, None, 7)),
            Box::new(IfItem::new(
                None,
                None,
                None,
                Box::new(TrueItem::new(None, None, None)),
                vec![Box::new(ContinueItem::new(None, None, None, 7))],
                Vec::new(),
            )),
        ]),
    );
    assert_eq!(while_item.get_breaks().len(), 1);
    assert_eq!(while_item.get_continues().len(), 1);
    assert_eq!(while_item.get_continues()[0].loop_id, 7);
}

#[test]
fn goto_item_block_and_printing() {
    let mut goto = GotoItem::new(None, None, None, Some("lbl".to_string()));
    assert_eq!(render(&goto), "\u{00a7}\u{00a7}goto(lbl)");
    assert!(goto.needs_semicolon());
    goto.target_commands = Some(vec![Box::new(BreakItem::new(None, None, None, 3))]);
    assert_eq!(goto.get_breaks().len(), 1);
    assert!(!goto.needs_semicolon());
    let text = render(&goto);
    assert!(text.starts_with("lbl:"), "got: {text}");
    assert!(text.contains("break"), "got: {text}");
}

#[test]
fn ternar_return_type_rules() {
    let ternar = TernarOpItem::new(
        None,
        None,
        None,
        Box::new(TrueItem::new(None, None, None)),
        Box::new(TypeItem::int()),
        Box::new(TypeItem::uint()),
    );
    assert_eq!(render(&ternar), "true ? int : uint");
    let return_type = ternar.return_type();
    assert!(
        return_type.item_equals(&TypeItem::number()),
        "number types unify to Number"
    );

    let ternar_bool = TernarOpItem::new(
        None,
        None,
        None,
        Box::new(TrueItem::new(None, None, None)),
        Box::new(TypeItem::boolean()),
        Box::new(TypeItem::boolean()),
    );
    assert!(ternar_bool.return_type().item_equals(&TypeItem::boolean()));
}

#[test]
fn comma_push_pop_temp_items() {
    let comma = CommaExpressionItem::new(None, None, None, vec![int(1), int(2)]);
    assert_eq!(render(&comma), "(1,2)");
    assert!(!comma.has_return_value());

    let push = PushItem::new(int(3));
    assert_eq!(render(&push), "\u{00a7}\u{00a7}push(3)");
    assert!(!push.has_return_value());

    let mut pop = PopItem::new(None, None, None);
    assert_eq!(render(&pop), "\u{00a7}\u{00a7}pop()");
    pop.resolved_value = Some(int(4));
    assert_eq!(render(&pop), "4");

    let temp = TemporaryItem::new(None, None, None, int(5), 7);
    assert_eq!(render(&temp), "_temp_7");
    assert_eq!(temp.get_temp_index(), 7);
    // Java: isSimpleValue delegates to the wrapped value
    // (IntegerValueItem is not simple in our port either).
    assert!(!temp.is_simple_value());

    let dup = DuplicateItem::new(None, None, None, int(6), 0);
    assert_eq!(render(&dup), "\u{00a7}\u{00a7}dup(6)");
    let dup_named = DuplicateItem::new(None, None, None, int(6), 3);
    assert_eq!(render(&dup_named), "_temp_3");

    let set_temp = SetTemporaryItem::new(None, None, None, int(8), 2, "push".to_string(), 1);
    let text = render(&set_temp);
    assert_eq!(text, "_temp_2 = 8", "got: {text}");
    assert_eq!(set_temp.suffix(), "push");
}

#[test]
fn not_item_invert_and_script_end() {
    let not_true = NotItem::new(None, None, None, Box::new(TrueItem::new(None, None, None)));
    assert_eq!(render(&not_true), "!true");
    // invert(!!x) = !x : NotItem(NotItem(true)) inverted is NotItem(true)
    let double_not = NotItem::new(None, None, None, Box::new(not_true.clone()));
    let inverted = GraphTargetItem::invert(&double_not, None);
    assert_eq!(render(inverted.as_ref()), "!true");

    let end = ScriptEndItem::new(None);
    assert_eq!(render(&end), "return;");
    assert!(!end.needs_semicolon());
}
