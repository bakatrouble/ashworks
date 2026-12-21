// SPDX-License-Identifier: LGPL-3.0-or-later
//! `FunctionActionItem` clone sharing (distilled regression
//! fixture for the corpus clone explosion: nested functions
//! mirror into both `actions` and `inner_functions`, so a
//! deep clone of `inner_functions` doubles the clone size
//! per nesting level and blows up exponentially; the list
//! is `Rc`-shared on clone like Java's list reference).

use std::collections::HashMap;

use ffdec_lib::flash::action::model::function_action_item::FunctionActionItem;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;

/// One nesting level shaped like the translate build:
/// `child` appears in `actions` and (cloned at build time,
/// as `inner_functions_from` does) in `inner_functions`.
fn level(child: &FunctionActionItem) -> FunctionActionItem {
    FunctionActionItem::new(
        None,
        None,
        "f".to_string(),
        Vec::new(),
        HashMap::new(),
        vec![child.clone_box()],
        Vec::new(),
        0,
        Vec::new(),
        vec![child.clone()],
        false,
        Vec::new(),
        None,
    )
}

#[test]
fn function_clone_shares_inner_functions() {
    let mut item = FunctionActionItem::new_empty();
    item.function_name = "leaf".to_string();
    for _ in 0..24 {
        item = level(&item);
    }
    let cloned = item.clone();
    // The inner-function list is shared, not re-cloned:
    // same backing allocation before and after the clone.
    assert_eq!(
        cloned.get_inner_functions().as_ptr(),
        item.get_inner_functions().as_ptr()
    );
    assert_eq!(cloned.get_inner_functions().len(), 1);
    assert_eq!(cloned.actions.len(), 1);
}
