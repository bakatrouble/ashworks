// SPDX-License-Identifier: LGPL-3.0-or-later
//! `Configuration.simplifyExpressions`
//! gate (Java Configuration.java:647-650, shipped default
//! false). Covers all three Java use sites:
//! `AVM2Code.toSourceOutput` stack simplify
//! (AVM2Code.java:1938) and `GraphTargetItem.appendTry`
//! simplify branch (GraphTargetItem.java:572) directly;
//! the AS2 `Action.actionsPartToTree` site
//! (Action.java:1379) shares the same cell and gate shape.
//! nextest runs each test in its own process, so flipping
//! the process-wide cell here cannot leak into other tests.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use ffdec_lib::flash::configuration::{set_simplify_expressions, simplify_expressions};
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;

use crate::avm2_property_fixture::make_abc;

fn ins(address: i64, code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(address, code, operands)
}

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

/// Runs `pushbyte 1, pushbyte 2, add, nop` through
/// `toSourceOutput` and reports the stack top after the
/// final nop iteration (where Java's gated simplify runs).
#[expect(clippy::expect_used, reason = "test fixture invariants")]
fn stack_top_after_add(simplify: bool) -> String {
    set_simplify_expressions(simplify);
    let mut code = Avm2Code::new();
    code.code.push(ins(0, avm2_instructions::PushByte, vec![1]));
    code.code.push(ins(0, avm2_instructions::PushByte, vec![2]));
    code.code.push(ins(0, avm2_instructions::Add, Vec::new()));
    code.code.push(ins(0, avm2_instructions::Nop, Vec::new()));
    code.mark_offsets();
    let end = code.code.len() - 1;

    let abc_rc = Rc::new(make_abc());
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    let mut max_temp = 0i32;
    let mut local_regs = ffdec_lib::graph::fast_hasher::fast_hash_map();
    let mut local_reg_types = ffdec_lib::graph::fast_hasher::fast_hash_map();
    let mut stack =
        ffdec_lib::graph::translate_stack::TranslateStack::new(Some("test".to_string()));
    let mut scope_stack = ffdec_lib::graph::scope_stack::ScopeStack::allowing_empty();
    let mut local_scope_stack = ffdec_lib::graph::scope_stack::ScopeStack::allowing_empty();
    let mut visited = vec![false; code.code.len()];
    let mut assignment_ips = ffdec_lib::graph::fast_hasher::fast_hash_map();
    let bottom_locals = Rc::new(RefCell::new(Vec::new()));
    let mut line_start = None;
    let mut params = ffdec_lib::flash::abc::avm2::avm2_code::to_source_output::ToSourceParams {
        max_temp_index: &mut max_temp,
        output: &mut output,
        swf_version: 0,
        call_stack: Vec::new(),
        set_local_pos_to_get_local_pos: Rc::new(RefCell::new(
            ffdec_lib::graph::fast_hasher::fast_hash_map(),
        )),
        this_has_default_to_primitive: false,
        line_start_item: &mut line_start,
        path: "test",
        is_static: false,
        script_index: 0,
        class_index: -1,
        local_regs: &mut local_regs,
        stack: &mut stack,
        scope_stack: &mut scope_stack,
        local_scope_stack: &mut local_scope_stack,
        abc: abc_rc,
        body: None,
        start: 0,
        end,
        local_reg_names: HashMap::new(),
        local_reg_types: &mut local_reg_types,
        fully_qualified_names: Vec::new(),
        visited: Some(&mut visited),
        local_reg_assignment_ips: &mut assignment_ips,
        bottom_stack_set_locals: Rc::clone(&bottom_locals),
        used_deobfuscations: std::collections::HashSet::new(),
        code_snapshot: Rc::new(code.clone()),
        seen_methods: std::collections::HashSet::new(),
    };
    code.to_source_output(&mut params)
        .expect("toSourceOutput ok");
    let top = params
        .stack
        .peek_rc()
        .expect("add result stays on the stack")
        .clone_box();
    set_simplify_expressions(false);
    if top.as_any().downcast_ref::<AddAvm2Item>().is_some() {
        "add".to_string()
    } else if let Some(int) = top.as_any().downcast_ref::<IntegerValueAvm2Item>() {
        format!("int({})", int.value)
    } else {
        "other".to_string()
    }
}

#[test]
fn shipped_default_is_false() {
    // nextest isolates processes; every test binary starts
    // at the shipped default (Configuration.java:647-650).
    assert!(!simplify_expressions());
}

#[test]
fn to_source_output_stack_simplify_is_gated() {
    // Gate off (Java shipped default): the Add item is
    // translated but never folded.
    assert_eq!(stack_top_after_add(false), "add");
    // Gate on: the nop iteration simplifies 1 + 2 to the
    // literal 3 (Java AVM2Code.java:1938).
    assert_eq!(stack_top_after_add(true), "int(3)");
}

#[test]
fn append_try_simplify_branch_is_gated() {
    let local_data = LocalData::new();
    let add = AddAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
    );

    set_simplify_expressions(false);
    let writer = add
        .tokens_try_coerce(
            ffdec_lib::graph::item_arena::alloc_current(Box::new(add.arena_copy())),
            &local_data,
            "int",
            false,
        )
        .render_as3();
    assert_eq!(writer.as_str(), "1 + 2");

    set_simplify_expressions(true);
    let writer = add
        .tokens_try_coerce(
            ffdec_lib::graph::item_arena::alloc_current(Box::new(add.arena_copy())),
            &local_data,
            "int",
            false,
        )
        .render_as3();
    assert_eq!(writer.as_str(), "3");
    set_simplify_expressions(false);
}
