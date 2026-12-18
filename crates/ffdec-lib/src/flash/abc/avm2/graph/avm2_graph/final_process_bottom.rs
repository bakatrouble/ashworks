// SPDX-License-Identifier: LGPL-3.0-or-later
//! Bottom-setlocals hoisting segment of
//! `AVM2Graph.finalProcess`: nested setlocals whose
//! registers sit at the stack bottom are hoisted
//! before their containing item with the value
//! hidden. Java identity (bottom-set membership,
//! chained-assignment check) ports over source
//! instruction addresses / structural equality
//! (documented deviations: parent-stack entries are clones in
//! the ported visitor helper, and the inserted
//! clone carries `hideValue` while the nested
//! original stays visible). The While-expression
//! rewrite is deferred: Java mutates the parent
//! item's commands in place, but the port passes
//! the parent as a plain reference (documented).

use std::collections::HashSet;

use crate::flash::abc::avm2::model::coerce_avm2_item::CoerceAvm2Item;
use crate::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph_target_item::helpers::visit_recursively_no_block;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface;
use crate::graph::model::and_item::AndItem;
use crate::graph::model::loop_item::as_loop_item;
use crate::graph::model::or_item::OrItem;

use super::Avm2Graph;
use super::check_enumeration_helpers::set_type_value;

/// Source-instruction-address key (Java identity
/// ported by stable instruction address; allocation
/// addresses are unsound under port cloning/dropping
/// between recording and matching — FLEX-250 gate).
fn item_addr(item: &dyn GraphTargetItem) -> Option<usize> {
    item.base()
        .src
        .as_ref()
        .and_then(|src| usize::try_from(src.get_address()).ok())
}

/// Collects bottom setlocals under a short-circuit
/// right side (Java first visitor).
struct RightSideCollector<'a> {
    bottom: &'a [usize],
    ignored: Vec<usize>,
}

impl GraphTargetRecursiveVisitorInterface for RightSideCollector<'_> {
    fn visit(&mut self, item: &dyn GraphTargetItem, _parent_stack: &[Box<dyn GraphTargetItem>]) {
        if item.as_any().downcast_ref::<SetLocalAvm2Item>().is_some()
            && let Some(addr) = item_addr(item)
            && self.bottom.contains(&addr)
        {
            self.ignored.push(addr);
        }
    }
}

/// Main hoisting visitor (Java second visitor;
/// right-side exclusion is applied by the caller
/// via `ignored_bottom_addrs`).
struct HoistCollector {
    bottom: Vec<usize>,
    found: Vec<(usize, Box<dyn GraphTargetItem>)>,
}

impl GraphTargetRecursiveVisitorInterface for HoistCollector {
    fn uses_parent_stack(&self) -> bool {
        true
    }

    fn visit(&mut self, item: &dyn GraphTargetItem, parent_stack: &[Box<dyn GraphTargetItem>]) {
        if item.as_any().downcast_ref::<SetLocalAvm2Item>().is_none() {
            return;
        }
        let Some(addr) = item_addr(item) else {
            return;
        };
        if !self.bottom.contains(&addr) {
            return;
        }
        if parent_stack.is_empty() {
            return;
        }
        let mut s = parent_stack.len() - 1;
        let parent_is_wrap = parent_stack[s]
            .as_any()
            .downcast_ref::<CoerceAvm2Item>()
            .is_some()
            || parent_stack[s]
                .as_any()
                .downcast_ref::<ConvertAvm2Item>()
                .is_some();
        if parent_is_wrap {
            if s == 0 {
                return;
            }
            s -= 1;
        }
        let parent = parent_stack[s].as_ref();
        let mut should_move = true;
        if crate::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item(parent)
            && set_type_value(parent)
                .is_some_and(|value| objects_value_equals(value.get_not_coerced().as_ref(), item))
        {
            // Chained assignment (Java identity check;
            // structural here, parents are clones).
            should_move = false;
        }
        if should_move {
            self.found.insert(0, (addr, item.clone_box()));
        }
    }
}

/// Bottom setlocals under the right sides of && / ||
/// inside `item` (Java first visitor pass).
fn ignored_bottom_addrs(item: &dyn GraphTargetItem, bottom: &[usize]) -> HashSet<usize> {
    struct Scan<'a> {
        bottom: &'a [usize],
        ignored: HashSet<usize>,
    }
    impl GraphTargetRecursiveVisitorInterface for Scan<'_> {
        fn visit(
            &mut self,
            item: &dyn GraphTargetItem,
            _parent_stack: &[Box<dyn GraphTargetItem>],
        ) {
            let right_side: Option<Box<dyn GraphTargetItem>> =
                if let Some(and_item) = item.as_any().downcast_ref::<AndItem>() {
                    Some(and_item.binary_base().right_side.clone_box())
                } else if let Some(or_item) = item.as_any().downcast_ref::<OrItem>() {
                    Some(or_item.binary_base().right_side.clone_box())
                } else {
                    None
                };
            if let Some(right_side) = right_side {
                let mut collector = RightSideCollector {
                    bottom: self.bottom,
                    ignored: Vec::new(),
                };
                visit_recursively_no_block(right_side.as_ref(), &mut collector);
                self.ignored.extend(collector.ignored);
            }
        }
    }
    let mut scan = Scan {
        bottom,
        ignored: HashSet::new(),
    };
    visit_recursively_no_block(item, &mut scan);
    scan.ignored
}

impl Avm2Graph {
    /// Java `finalProcess` bottom-setlocals segment.
    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "faithful port of the Java bottom-setlocals hoisting segment"
    )]
    pub(super) fn final_process_bottom_setlocals(
        &self,
        _parent: Option<&dyn GraphTargetItem>,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
        local_data: &mut FinalProcessLocalData,
    ) {
        let _ = self;
        if local_data.avm2_bottom_set_locals.is_empty() {
            return;
        }
        let mut modified = false;
        let mut i = 0usize;
        while i < list.len() {
            let skip = as_loop_item(list[i].as_ref()).is_some()
                || list[i]
                    .as_any()
                    .downcast_ref::<crate::flash::abc::avm2::model::with_end_avm2_item::WithEndAvm2Item>()
                    .is_some();
            if skip {
                i += 1;
                continue;
            }
            let bottom_snapshot = local_data.avm2_bottom_set_locals.clone();
            let ignored = ignored_bottom_addrs(list[i].as_ref(), &bottom_snapshot);
            let mut collector = HoistCollector {
                bottom: bottom_snapshot,
                found: Vec::new(),
            };
            visit_recursively_no_block(list[i].as_ref(), &mut collector);
            let found: Vec<(usize, Box<dyn GraphTargetItem>)> = collector
                .found
                .into_iter()
                .filter(|(addr, _)| !ignored.contains(addr))
                .collect();
            for (addr, set_loc) in found {
                let mut inserted = set_loc.clone_box();
                if let Some(inserted_local) =
                    inserted.as_any_mut().downcast_mut::<SetLocalAvm2Item>()
                {
                    inserted_local.hide_value = true;
                }
                list.insert(i, inserted);
                i += 1;
                modified = true;
                if let Some(pos) = local_data
                    .avm2_bottom_set_locals
                    .iter()
                    .position(|key| *key == addr)
                {
                    local_data.avm2_bottom_set_locals.remove(pos);
                }
            }
            i += 1;
        }
        let _ = modified;
        // Java While-expression rewrite (parent
        // mutation) deferred — see module doc.
    }
}
