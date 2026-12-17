// SPDX-License-Identifier: LGPL-3.0-or-later
//! Set-temporary declarations of `Graph` (split of
//! `Graph.java`): `handleSetTemporaryDeclarations` — marks
//! top-level set-temporaries as declarations and inserts
//! declaration copies for nested (non-block) ones.

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

impl Graph {
    /// Marks declaration set-temporaries (Java
    /// `handleSetTemporaryDeclarations`).
    pub fn handle_set_temporary_declarations(&mut self, items: &mut Vec<Box<dyn GraphTargetItem>>) {
        let mut i = 0;
        while i < items.len() {
            if let Some(st) = items[i].as_any_mut().downcast_mut::<SetTemporaryItem>() {
                st.declaration = true;
            }
            // Insert declaration copies before nested
            // set-temporaries (Java visitRecursivelyNoBlock
            // inserts at i, advancing i past inserted items).
            let nested: Vec<(i32, String, i32)> = collect_nested_set_temporaries(items[i].as_ref());
            let mut insert_at = i;
            for (temp_index, suffix, ref_count) in nested {
                let dec = SetTemporaryItem::new(
                    self.dialect.clone(),
                    None,
                    None,
                    // Java passes null value; port requires a
                    // boxed placeholder — use an any-item-free
                    // empty command.
                    Box::new(crate::graph::model::empty_command::EmptyCommand::new(None)),
                    temp_index,
                    suffix,
                    ref_count,
                );
                let mut dec = dec;
                dec.declaration = true;
                items.insert(insert_at, Box::new(dec));
                insert_at += 1;
            }
            i = insert_at;
            if is_block_item(items[i].as_ref())
                && let Some(subs) = block_subs_mut(&mut items[i])
            {
                for sub in subs {
                    self.handle_set_temporary_declarations(sub);
                }
            }
            i += 1;
        }
    }
}

/// Collects nested set-temporary descriptors (Java
/// `visitRecursivelyNoBlock` over the item, excluding the
/// item itself when it is a set-temporary at top level —
/// Java visits the item too, but the top-level item is
/// handled by the outer check; nested ones produce
/// declarations).
fn collect_nested_set_temporaries(item: &dyn GraphTargetItem) -> Vec<(i32, String, i32)> {
    struct Collector(Vec<(i32, String, i32)>);
    impl crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface for Collector {
        fn visit(&mut self, visited: &dyn GraphTargetItem) -> bool {
            if let Some(st) = visited.as_any().downcast_ref::<SetTemporaryItem>() {
                self.0
                    .push((st.temp_index, st.suffix().to_string(), st.ref_count));
            }
            visited.visit_children_no_block(self);
            true
        }
    }
    let mut collector = Collector(Vec::new());
    item.visit_children_no_block(&mut collector);
    collector.0
}
