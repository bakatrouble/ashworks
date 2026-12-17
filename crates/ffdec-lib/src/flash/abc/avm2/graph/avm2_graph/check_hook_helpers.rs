// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helper split of the `check` hook: strict-eq
//! side extraction and register-side analysis.

use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_eq_avm2_item::StrictEqAvm2Item;
use crate::flash::abc::avm2::model::operations::strict_neq_avm2_item::StrictNeqAvm2Item;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::binary_op::BinaryOp;

/// Left/right sides of a strict comparison.
pub(super) type StrictSides = (Box<dyn GraphTargetItem>, Box<dyn GraphTargetItem>);

pub(super) fn opt_part_eq(left: Option<&GraphPartRef>, right: Option<&GraphPartRef>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(a), Some(b)) => part_eq(a, b),
        _ => false,
    }
}

pub(super) fn clone_items(items: &[Box<dyn GraphTargetItem>]) -> Vec<Box<dyn GraphTargetItem>> {
    items.iter().map(|item| item.clone_box()).collect()
}

pub(super) fn strict_sides(
    item: &dyn GraphTargetItem,
) -> Option<(Box<dyn GraphTargetItem>, Box<dyn GraphTargetItem>)> {
    if let Some(eq) = item.as_any().downcast_ref::<StrictEqAvm2Item>() {
        Some(strict_sides_from_eq(eq))
    } else {
        item.as_any()
            .downcast_ref::<StrictNeqAvm2Item>()
            .map(|ne| strict_sides_from_ne(ne))
    }
}

pub(super) fn strict_sides_from_eq(
    item: &StrictEqAvm2Item,
) -> (Box<dyn GraphTargetItem>, Box<dyn GraphTargetItem>) {
    (
        item.binary_base().get_left_side().clone_box(),
        item.binary_base().get_right_side().clone_box(),
    )
}

pub(super) fn strict_sides_from_ne(
    item: &StrictNeqAvm2Item,
) -> (Box<dyn GraphTargetItem>, Box<dyn GraphTargetItem>) {
    (
        item.binary_base().get_left_side().clone_box(),
        item.binary_base().get_right_side().clone_box(),
    )
}

pub(super) fn register_sides(
    left: &[Box<dyn GraphTargetItem>],
    right: &[Box<dyn GraphTargetItem>],
) -> (i32, i32) {
    let mut left_reg: i32 = -1;
    let mut right_reg: i32 = -1;
    for i in 0..left.len() {
        if left_reg != -3
            && let Some(local) = left[i].as_any().downcast_ref::<LocalRegAvm2Item>()
        {
            let reg = local.reg_index;
            if left_reg == -1 {
                left_reg = reg;
            } else if left_reg != reg {
                left_reg = -2;
            }
        } else {
            left_reg = -3;
        }
        if right_reg != -3
            && let Some(local) = right[i].as_any().downcast_ref::<LocalRegAvm2Item>()
        {
            let reg = local.reg_index;
            if right_reg == -1 {
                right_reg = reg;
            } else if right_reg != reg {
                right_reg = -2;
            }
        } else {
            right_reg = -3;
        }
    }
    (left_reg, right_reg)
}
