// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.CompoundableBinaryOp`:
//! marker interface extending `BinaryOp` (compound assignment
//! targets such as `+=`).

use super::binary_op::BinaryOp;
use crate::graph::graph_target_item::GraphTargetItem;

/// Compoundable binary operation (Java `CompoundableBinaryOp`).
pub trait CompoundableBinaryOp: BinaryOp {}

/// Left side, right side, and operator of a binary-op item.
pub type BinaryOpSides = (Box<dyn GraphTargetItem>, Box<dyn GraphTargetItem>, String);

/// Left side, right side, and operator of a binary-op
/// item (Java `BinaryOp` getters); concrete types
/// enumerated as in [`is_compoundable_binary_op`].
#[must_use]
pub fn binary_op_sides(item: &dyn GraphTargetItem) -> Option<BinaryOpSides> {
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
    use crate::graph::model::and_or_items::{AndItem, OrItem};
    use crate::graph::model::binary_op_item::BinaryOpItemBase;

    fn sides(base: &BinaryOpItemBase) -> BinaryOpSides {
        (
            base.left_side.clone_box(),
            base.right_side.clone_box(),
            base.operator.clone(),
        )
    }

    let any = item.as_any();
    if let Some(item) = any.downcast_ref::<AddAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<SubtractAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<MultiplyAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<DivideAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<ModuloAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<BitAndAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<BitOrAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<BitXorAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<LShiftAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<RShiftAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<URShiftAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<NullCoalesceAvm2Item>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<AndItem>() {
        return Some(sides(item.binary_base()));
    }
    if let Some(item) = any.downcast_ref::<OrItem>() {
        return Some(sides(item.binary_base()));
    }
    None
}

/// Whether `item` is a compoundable binary operation
/// (Java `instanceof CompoundableBinaryOp`); concrete
/// types enumerated (the port has no trait-object
/// downcast to `CompoundableBinaryOp`).
#[must_use]
pub fn is_compoundable_binary_op(item: &dyn GraphTargetItem) -> bool {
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
    use crate::graph::model::and_or_items::{AndItem, OrItem};

    let any = item.as_any();
    any.downcast_ref::<AddAvm2Item>().is_some()
        || any.downcast_ref::<SubtractAvm2Item>().is_some()
        || any.downcast_ref::<MultiplyAvm2Item>().is_some()
        || any.downcast_ref::<DivideAvm2Item>().is_some()
        || any.downcast_ref::<ModuloAvm2Item>().is_some()
        || any.downcast_ref::<BitAndAvm2Item>().is_some()
        || any.downcast_ref::<BitOrAvm2Item>().is_some()
        || any.downcast_ref::<BitXorAvm2Item>().is_some()
        || any.downcast_ref::<LShiftAvm2Item>().is_some()
        || any.downcast_ref::<RShiftAvm2Item>().is_some()
        || any.downcast_ref::<URShiftAvm2Item>().is_some()
        || any.downcast_ref::<NullCoalesceAvm2Item>().is_some()
        || any.downcast_ref::<AndItem>().is_some()
        || any.downcast_ref::<OrItem>().is_some()
}
