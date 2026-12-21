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

use std::any::Any;

use crate::flash::EcmaValue;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::ecma::{ecma_equals, ecma_strict_equals, to_float_point};
use crate::graph::equals_type_item::EqualsTypeItem;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_EQUALITY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::logical_op_item::LogicalOpItem;
use crate::graph::not_equals_type_item::NotEqualsTypeItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::inverted::Inverted;

use super::comparison_macro::comparison_item;

#[expect(
    clippy::unnecessary_wraps,
    reason = "uniform result-closure signature: the macro result hook returns Option for no-result items"
)]
pub(crate) fn eq_result(left: &EcmaValue, right: &EcmaValue, version2: bool) -> Option<EcmaValue> {
    if version2 {
        Some(EcmaValue::Bool(ecma_equals(left, right)))
    } else {
        Some(EcmaValue::Bool(
            to_float_point(left) == to_float_point(right),
        ))
    }
}

#[expect(
    clippy::float_cmp,
    reason = "Java Action.toFloatPoint inequality compares exact double values"
)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "uniform result-closure signature: the macro result hook returns Option for no-result items"
)]
fn neq_result(left: &EcmaValue, right: &EcmaValue, version2: bool) -> Option<EcmaValue> {
    if version2 {
        Some(EcmaValue::Bool(!ecma_equals(left, right)))
    } else {
        Some(EcmaValue::Bool(
            to_float_point(left) != to_float_point(right),
        ))
    }
}

comparison_item!(
    EqActionItem,
    PRECEDENCE_EQUALITY,
    "==",
    None,
    None,
    eq_result,
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![crate::graph::unit_arena::alloc_source_box_current(
        Box::new(crate::flash::action::swf5::ActionEquals2::new())
    )],
    v2,
    "Equals (Java `EqActionItem`)."
);
comparison_item!(
    NeqActionItem,
    PRECEDENCE_EQUALITY,
    "!=",
    None,
    None,
    neq_result,
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf5::ActionEquals2::new()
        )),
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf4::ActionNot::new()
        )),
    ],
    v2,
    "Not equals (Java `NeqActionItem`)."
);
comparison_item!(
    StrictEqActionItem,
    PRECEDENCE_EQUALITY,
    "===",
    None,
    None,
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| Some(EcmaValue::Bool(ecma_strict_equals(
        left, right
    ))),
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![crate::graph::unit_arena::alloc_source_box_current(
        Box::new(crate::flash::action::swf6::ActionStrictEquals::new())
    )],
    plain,
    "Strict equals (Java `StrictEqActionItem`)."
);
comparison_item!(
    StrictNeqActionItem,
    PRECEDENCE_EQUALITY,
    "!==",
    None,
    None,
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| {
        Some(EcmaValue::Bool(!ecma_strict_equals(left, right)))
    },
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf6::ActionStrictEquals::new()
        )),
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf4::ActionNot::new()
        )),
    ],
    plain,
    "Strict not equals (Java `StrictNeqActionItem`)."
);

impl EqActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(NeqActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            crate::graph::item_arena::clone_id(self.bin.left_side),
            crate::graph::item_arena::clone_id(self.bin.right_side),
            self.version2,
        )))
    }
}

impl NeqActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(EqActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            crate::graph::item_arena::clone_id(self.bin.left_side),
            crate::graph::item_arena::clone_id(self.bin.right_side),
            self.version2,
        )))
    }
}

impl StrictEqActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(StrictNeqActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            crate::graph::item_arena::clone_id(self.bin.left_side),
            crate::graph::item_arena::clone_id(self.bin.right_side),
        )))
    }
}

impl StrictNeqActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(StrictEqActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            crate::graph::item_arena::clone_id(self.bin.left_side),
            crate::graph::item_arena::clone_id(self.bin.right_side),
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
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.invert_item()
    }
}

impl LogicalOpItem for NeqActionItem {
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.invert_item()
    }
}

impl Inverted for NeqActionItem {
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.invert_item()
    }
}

impl EqualsTypeItem for EqActionItem {}
impl EqualsTypeItem for StrictEqActionItem {}
impl NotEqualsTypeItem for NeqActionItem {}
impl NotEqualsTypeItem for StrictNeqActionItem {}
