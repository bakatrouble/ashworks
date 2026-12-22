// SPDX-License-Identifier: LGPL-3.0-or-later
//! Compile-fail case (FLEX-396 completeness (a)): cloning a
//! concrete item value must not compile — items are not
//! `Clone`; duplication goes through `arena_copy` /
//! `ItemArena::copy_subtree` only.

fn main() {
    let item = ffdec_lib::graph::model::pop_item::PopItem::fresh_for_stack();
    let _cloned = item.clone();
}
