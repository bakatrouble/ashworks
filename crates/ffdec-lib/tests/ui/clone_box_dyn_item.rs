// SPDX-License-Identifier: LGPL-3.0-or-later
//! Compile-fail case (FLEX-396 completeness (a)): cloning a
//! `Box<dyn GraphTargetItem>` must not compile — item
//! duplication goes through `ItemArena::copy_subtree` only.

fn main() {
    let boxed: Box<dyn ffdec_lib::graph::graph_target_item::GraphTargetItem> =
        Box::new(ffdec_lib::graph::model::pop_item::PopItem::fresh_for_stack());
    let _cloned = boxed.clone();
}
