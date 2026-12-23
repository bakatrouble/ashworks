// SPDX-License-Identifier: LGPL-3.0-or-later
//! Compile-fail case: cloning a
//! `GraphItem` enum value must not compile — item
//! duplication goes through `ItemArena::copy_subtree` only.

fn main() {
    let item: ffdec_graph::item_enum::GraphItem =
        ffdec_graph::item_enum::GraphItem::from(
            ffdec_graph::model::pop_item::PopItem::fresh_for_stack(),
        );
    let _cloned = item.clone();
}
