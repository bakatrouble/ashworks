// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the equality AS2 operations:
//! `EqActionItem`, `NeqActionItem`, `StrictEqActionItem`,
//! `StrictNeqActionItem`, plus the shared comparison
//! macro the relational/string batches reuse (split of
//! the `operations` package module for the <400-line
//! layout limit; mapping in the port map — the items are
//! thin `BinaryOpItem` subclasses differing only in
//! precedence/operator/coerces/result/invert target).
//!
//! Documented deviations:
//! - `toSource` deferred with `ActionSourceGenerator`.
//! - `getResult` requires both operand results
//!   (missing-result stance, see `arithmetic` doc);
//!   Java's `Undefined` compare sentinel ports as
//!   `EcmaValue::Undefined`.
//! - Port result closures take `(left, right,
//!   version2)`; Java statics take `(rightResult,
//!   leftResult[, version2])`.
//! - `invert` helpers are inherent `invert_item` fns
//!   feeding the `LogicalOpItem`/`Inverted` trait impls
//!   (Java uses one method for both interfaces).

use ash_ast::as2::ast::BinaryOperator;

use crate::graph::action_model::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::graph::ecma::{ecma_equals, ecma_strict_equals, to_float_point};
use crate::graph::equals_type_item::EqualsTypeItem;
use crate::graph::eval_value::EcmaValue;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_EQUALITY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::{BinaryOpItemBase, BinaryOpItemBaseInputs};
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::model::logical_op_item::LogicalOpItem;
use crate::graph::not_equals_type_item::NotEqualsTypeItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::inverted::Inverted;

use super::comparison_macro::comparison_item;
use super::comparison_macro2::comparison_item_plain;
use crate::graph::action_wire::swf4::ActionNot;
use crate::graph::action_wire::swf5::ActionEquals2;
use crate::graph::action_wire::swf6::ActionStrictEquals;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::alloc_current;
use crate::graph::unit_arena::alloc_source_box_current;
use crate::numconv::exact_eq;

pub(crate) fn eq_result(left: &EcmaValue, right: &EcmaValue, version2: bool) -> EcmaValue {
    if version2 {
        EcmaValue::Bool(ecma_equals(left, right))
    } else {
        EcmaValue::Bool(to_float_point(left) == to_float_point(right))
    }
}

fn neq_result(left: &EcmaValue, right: &EcmaValue, version2: bool) -> EcmaValue {
    if version2 {
        EcmaValue::Bool(!ecma_equals(left, right))
    } else {
        EcmaValue::Bool(!exact_eq(to_float_point(left), to_float_point(right)))
    }
}

comparison_item!(
    EqActionItem,
    PRECEDENCE_EQUALITY,
    BinaryOperator::Equal,
    None,
    None,
    eq_result,
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![alloc_source_box_current(Box::new(ActionEquals2::new()))],
    v2,
    "Equals (Java `EqActionItem`)."
);
comparison_item!(
    NeqActionItem,
    PRECEDENCE_EQUALITY,
    BinaryOperator::NotEqual,
    None,
    None,
    neq_result,
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![
        alloc_source_box_current(Box::new(ActionEquals2::new())),
        alloc_source_box_current(Box::new(ActionNot::new())),
    ],
    v2,
    "Not equals (Java `NeqActionItem`)."
);
comparison_item_plain!(
    StrictEqActionItem,
    PRECEDENCE_EQUALITY,
    BinaryOperator::StrictEqual,
    None,
    None,
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(ecma_strict_equals(
        left, right
    ))),
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![alloc_source_box_current(
        Box::new(ActionStrictEquals::new())
    )],
    plain,
    "Strict equals (Java `StrictEqActionItem`)."
);
comparison_item_plain!(
    StrictNeqActionItem,
    PRECEDENCE_EQUALITY,
    BinaryOperator::StrictNotEqual,
    None,
    None,
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| {
        Some(EcmaValue::Bool(!ecma_strict_equals(left, right)))
    },
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![
        alloc_source_box_current(Box::new(ActionStrictEquals::new())),
        alloc_source_box_current(Box::new(ActionNot::new())),
    ],
    plain,
    "Strict not equals (Java `StrictNeqActionItem`)."
);

impl EqActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> ItemId {
        alloc_current(Box::new(NeqActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.bin.left_side,
            self.bin.right_side,
            self.version2,
        )))
    }
}

impl NeqActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> ItemId {
        alloc_current(Box::new(EqActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.bin.left_side,
            self.bin.right_side,
            self.version2,
        )))
    }
}

impl StrictEqActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> ItemId {
        alloc_current(Box::new(StrictNeqActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.bin.left_side,
            self.bin.right_side,
        )))
    }
}

impl StrictNeqActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> ItemId {
        alloc_current(Box::new(StrictEqActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.bin.left_side,
            self.bin.right_side,
        )))
    }
}

macro_rules! impl_invert {
    ($name:ty) => {
        impl LogicalOpItem for $name {
            fn invert(
                &self,
                _src: Option<crate::graph::item_arena::SourceId>,
                _self_id: crate::graph::item_arena::ItemId,
            ) -> crate::graph::item_arena::ItemId {
                self.invert_item()
            }
        }
        impl Inverted for $name {
            fn invert(
                &self,
                _src: Option<crate::graph::item_arena::SourceId>,
                _self_id: crate::graph::item_arena::ItemId,
            ) -> crate::graph::item_arena::ItemId {
                self.invert_item()
            }
        }
    };
}

impl_invert!(StrictEqActionItem);
impl_invert!(StrictNeqActionItem);

impl LogicalOpItem for EqActionItem {
    fn invert(&self, _src: Option<SourceId>, _self_id: ItemId) -> ItemId {
        self.invert_item()
    }
}

impl LogicalOpItem for NeqActionItem {
    fn invert(&self, _src: Option<SourceId>, _self_id: ItemId) -> ItemId {
        self.invert_item()
    }
}

impl Inverted for NeqActionItem {
    fn invert(&self, _src: Option<SourceId>, _self_id: ItemId) -> ItemId {
        self.invert_item()
    }
}

impl EqualsTypeItem for EqActionItem {}
impl EqualsTypeItem for StrictEqActionItem {}
impl NotEqualsTypeItem for NeqActionItem {}
impl NotEqualsTypeItem for StrictNeqActionItem {}
