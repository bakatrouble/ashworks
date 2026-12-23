// SPDX-License-Identifier: LGPL-3.0-or-later
//! Compile-fail case (FLEX-396 completeness (a)): cloning a
//! `GraphItem` enum value must not compile — item
//! duplication goes through `ItemArena::copy_subtree` only.

fn main() {
    let item: ffdec_lib::graph::item_enum::GraphItem =
        ffdec_lib::graph::item_enum::GraphItem::from(
            ffdec_lib::graph::model::pop_item::PopItem::fresh_for_stack(),
        );
    let _cloned = item.clone();
}
