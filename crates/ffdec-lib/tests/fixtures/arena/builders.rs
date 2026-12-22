// SPDX-License-Identifier: LGPL-3.0-or-later
//! Synthetic arena resource-fixture builders (FLEX-396
//! completeness part (d)).
//!
//! Each builder reproduces one corpus offender's *pattern*
//! as arena item DAGs in the current unit arena (callers
//! install one via `open_unit` first):
//!
//! - [`nested_functions`]: deep nested-function mirroring
//!   (row 60 pattern — shared inner functions referenced by
//!   id at every level, never deep-copied).
//! - [`budget_dag`]: fully shared binary DAG (rows
//!   190/345/521 pattern — print walks exponentially many
//!   paths over a linear-size DAG and must trip the arena
//!   copy budget with `printGraph work budget exceeded.`).
//! - [`straight_line`]: ~106k-action straight-line comma
//!   list (row 14815 pattern).

use ffdec_lib::flash::action::model::function_action_item::FunctionActionItemArgs;
use ffdec_lib::graph::item_arena::{ItemId, alloc_current};
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;

/// Integer literal item id.
fn int_item(value: i32) -> ItemId {
    alloc_current(Box::new(IntegerValueItem::new(None, None, None, value)))
}

/// Chain of `depth` nested function items; each level's body
/// is the previous level plus an integer literal.
pub fn nested_functions(depth: usize) -> ItemId {
    use ffdec_lib::flash::action::model::function_action_item::FunctionActionItem;

    let mut current = alloc_current(Box::new(FunctionActionItem::new(FunctionActionItemArgs {
        instruction: None,
        line_start_ins: None,
        function_name: "f0".to_string(),
        param_names: Vec::new(),
        reg_names: std::collections::HashMap::new(),
        actions: vec![int_item(0)],
        constants: Vec::new(),
        reg_start: 0,
        variables: Vec::new(),
        inner_functions: Vec::new(),
        has_eval: false,
        param_positions: Vec::new(),
        param_registers: None,
    })));
    for level in 1..depth {
        current = alloc_current(Box::new(FunctionActionItem::new(FunctionActionItemArgs {
            instruction: None,
            line_start_ins: None,
            function_name: format!("f{level}"),
            param_names: Vec::new(),
            reg_names: std::collections::HashMap::new(),
            actions: vec![current, int_item(i32::try_from(level).unwrap_or(i32::MAX))],
            constants: Vec::new(),
            reg_start: 0,
            variables: Vec::new(),
            inner_functions: Vec::new(),
            has_eval: false,
            param_positions: Vec::new(),
            param_registers: None,
        })));
    }
    current
}

/// Fully shared binary DAG of the given depth: level `k` is
/// `level_k-1 + level_k-1` over the *same* arena id.
pub fn budget_dag(depth: usize) -> ItemId {
    use ffdec_lib::flash::action::model::operations::add_action_item::AddActionItem;

    let mut current = int_item(1);
    for _ in 0..depth {
        current = alloc_current(Box::new(AddActionItem::new(
            None, None, current, current, false,
        )));
    }
    current
}

/// Straight-line command list of `count` integer literals
/// (row 14815 pattern: a long flat graph command list).
pub fn straight_line(count: usize) -> Vec<ItemId> {
    (0..count)
        .map(|i| int_item(i32::try_from(i).unwrap_or(i32::MAX)))
        .collect()
}
