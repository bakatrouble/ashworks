// SPDX-License-Identifier: LGPL-3.0-or-later
//! `FunctionActionItem` clone sharing (distilled regression
//! fixture for the corpus clone explosion: nested functions
//! mirror into both `actions` and `inner_functions`, so a
//! deep clone of `inner_functions` doubles the clone size
//! per nesting level and blows up exponentially; the list
//! now holds arena ids, copied in O(1) on clone).

use ffdec_lib::flash::action::model::function_action_item::FunctionActionItemArgs;
use std::collections::HashMap;

use ffdec_lib::flash::action::model::function_action_item::FunctionActionItem;
use ffdec_lib::graph::item_arena::ItemArena;

/// One nesting level shaped like the translate build:
/// `child` appears in `actions` and (cloned at build time,
/// as `inner_functions_from` does) in `inner_functions`.
fn level(arena: &mut ItemArena, child: &FunctionActionItem) -> FunctionActionItem {
    let inner = arena.alloc(Box::new(child.arena_copy()));
    let body_child = arena.alloc(Box::new(child.arena_copy()));
    FunctionActionItem::new(FunctionActionItemArgs {
        instruction: None,
        line_start_ins: None,
        function_name: "f".to_string(),
        param_names: Vec::new(),
        reg_names: HashMap::new(),
        actions: vec![body_child],
        constants: Vec::new(),
        reg_start: 0,
        variables: Vec::new(),
        inner_functions: vec![inner],
        has_eval: false,
        param_positions: Vec::new(),
        param_registers: None,
    })
}

#[test]
fn function_clone_shares_inner_functions() {
    let mut arena = ItemArena::new();
    let mut item = FunctionActionItem::new_empty();
    item.function_name = "leaf".to_string();
    for _ in 0..24 {
        item = level(&mut arena, &item);
    }
    let cloned = item.arena_copy();
    // Inner-function ids are copied, never re-cloned:
    // identical id list before and after the clone.
    assert_eq!(cloned.get_inner_functions(), item.get_inner_functions());
    assert_eq!(cloned.get_inner_functions().len(), 1);
    assert_eq!(cloned.actions.len(), 1);
}
