// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.CompoundableBinaryOp`:
//! marker interface extending `BinaryOp` (compound assignment
//! targets such as `+=`).

use ash_ast::as2::ast::BinaryOperator;

use super::binary_op::BinaryOp;
use crate::flash::abc::avm2::model::null_coalesce_avm2_item::NullCoalesceAvm2Item;
use crate::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_and_avm2_item::BitAndAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_or_avm2_item::BitOrAvm2Item;
use crate::flash::abc::avm2::model::operations::bit_xor_avm2_item::BitXorAvm2Item;
use crate::flash::abc::avm2::model::operations::divide_avm2_item::DivideAvm2Item;
use crate::flash::abc::avm2::model::operations::lshift_avm2_item::LShiftAvm2Item;
use crate::flash::abc::avm2::model::operations::modulo_avm2_item::ModuloAvm2Item;
use crate::flash::abc::avm2::model::operations::multiply_avm2_item::MultiplyAvm2Item;
use crate::flash::abc::avm2::model::operations::rshift_avm2_item::RShiftAvm2Item;
use crate::flash::abc::avm2::model::operations::subtract_avm2_item::SubtractAvm2Item;
use crate::flash::abc::avm2::model::operations::urshift_avm2_item::URShiftAvm2Item;
use crate::flash::action::model::operations::{
    AddActionItem, AndActionItem, BitAndActionItem, BitOrActionItem, BitXorActionItem,
    DivideActionItem, LShiftActionItem, ModuloActionItem, MultiplyActionItem, OrActionItem,
    RShiftActionItem, SubtractActionItem, URShiftActionItem,
};
use crate::graph::item_enum::GraphItem;

use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::with_item;
use crate::graph::model::and_or_items::{AndItem, OrItem};
use crate::graph::model::binary_op_item::BinaryOpItemBase;

/// Compoundable binary operation (Java `CompoundableBinaryOp`).
pub trait CompoundableBinaryOp: BinaryOp {}

/// Left side, right side, and operator of a binary-op item.
pub type BinaryOpSides = (ItemId, ItemId, BinaryOperator);

/// Left side, right side, and operator of a binary-op
/// item (Java `BinaryOp` getters); concrete types
/// enumerated as in [`is_compoundable_binary_op`].
#[must_use]
pub fn binary_op_sides(item_id: ItemId) -> Option<BinaryOpSides> {
    with_item(item_id, binary_op_sides_of_item).flatten()
}

fn binary_op_sides_of_item(item: &GraphItem) -> Option<BinaryOpSides> {
    fn sides(base: &BinaryOpItemBase) -> BinaryOpSides {
        (base.left_side, base.right_side, base.operator)
    }

    if let Some(item) = item.as_item::<AddAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<SubtractAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<MultiplyAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<DivideAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<ModuloAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<BitAndAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<BitOrAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<BitXorAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<LShiftAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<RShiftAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<URShiftAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<NullCoalesceAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<AndItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<AddActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<SubtractActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<MultiplyActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<DivideActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<ModuloActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<BitAndActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<BitOrActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<BitXorActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<LShiftActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<RShiftActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<URShiftActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<AndActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<OrActionItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = item.as_item::<OrItem>() {
        return Some(sides(item.binary_base()));
    }
    None
}

/// Whether `item` is a compoundable binary operation
/// (Java `instanceof CompoundableBinaryOp`); concrete
/// types enumerated (the port has no trait-object
/// downcast to `CompoundableBinaryOp`).
#[must_use]
pub fn is_compoundable_binary_op(item_id: ItemId) -> bool {
    with_item(item_id, is_compoundable_binary_op_item).unwrap_or_default()
}

fn is_compoundable_binary_op_item(item: &GraphItem) -> bool {
    item.as_item::<AddAvm2Item>().is_some()
        || item.as_item::<SubtractAvm2Item>().is_some()
        || item.as_item::<MultiplyAvm2Item>().is_some()
        || item.as_item::<DivideAvm2Item>().is_some()
        || item.as_item::<ModuloAvm2Item>().is_some()
        || item.as_item::<BitAndAvm2Item>().is_some()
        || item.as_item::<BitOrAvm2Item>().is_some()
        || item.as_item::<BitXorAvm2Item>().is_some()
        || item.as_item::<LShiftAvm2Item>().is_some()
        || item.as_item::<RShiftAvm2Item>().is_some()
        || item.as_item::<URShiftAvm2Item>().is_some()
        || item.as_item::<NullCoalesceAvm2Item>().is_some()
        || item.as_item::<AndItem>().is_some()
        || item.as_item::<OrItem>().is_some()
        || item.as_item::<AddActionItem>().is_some()
        || item.as_item::<SubtractActionItem>().is_some()
        || item.as_item::<MultiplyActionItem>().is_some()
        || item.as_item::<DivideActionItem>().is_some()
        || item.as_item::<ModuloActionItem>().is_some()
        || item.as_item::<BitAndActionItem>().is_some()
        || item.as_item::<BitOrActionItem>().is_some()
        || item.as_item::<BitXorActionItem>().is_some()
        || item.as_item::<LShiftActionItem>().is_some()
        || item.as_item::<RShiftActionItem>().is_some()
        || item.as_item::<URShiftActionItem>().is_some()
        || item.as_item::<AndActionItem>().is_some()
        || item.as_item::<OrActionItem>().is_some()
}
