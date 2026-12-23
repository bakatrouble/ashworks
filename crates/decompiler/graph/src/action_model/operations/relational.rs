// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the relational AS2 operations:
//! `LtActionItem`, `LeActionItem`, `GtActionItem`,
//! `GeActionItem` (split of the `operations` package
//! module; shared macro and deviations in
//! `comparisons`).

use ash_ast::as2::ast::BinaryOperator;

use crate::action_model::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::ecma::{ecma_compare, to_float_point};
use crate::eval_value::EcmaValue;
use crate::graph_target_item::{GraphTargetItem, PRECEDENCE_RELATIONAL, TargetBase};
use crate::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::model::binary_op::BinaryOp;
use crate::model::binary_op_item::{BinaryOpItemBase, BinaryOpItemBaseInputs};
use crate::model::local_data::{RenderState, SharedContext};
use crate::model::logical_op_item::LogicalOpItem;
use crate::simple_value::SimpleValue;
use crate::type_item::TypeItem;

use super::comparison_macro::comparison_item;
use super::comparison_macro2::comparison_item_plain;
use super::inverted::Inverted;
use crate::action_wire::swf4::ActionNot;
use crate::action_wire::swf5::ActionLess2;
use crate::action_wire::swf6::ActionGreater;
use crate::item_arena::ItemId;
use crate::item_arena::SourceId;
use crate::item_arena::alloc_current;
use crate::unit_arena::alloc_source_box_current;

#[must_use]
pub fn lt_result(left: &EcmaValue, right: &EcmaValue, version2: bool) -> EcmaValue {
    if version2 {
        return match ecma_compare(left, right) {
            None => EcmaValue::Undefined,
            Some(-1) => EcmaValue::Bool(true),
            Some(_) => EcmaValue::Bool(false),
        };
    }
    EcmaValue::Bool(to_float_point(left) < to_float_point(right))
}

fn ge_result(left: &EcmaValue, right: &EcmaValue, version2: bool) -> EcmaValue {
    if version2 {
        return match ecma_compare(left, right) {
            None => EcmaValue::Undefined,
            Some(-1) => EcmaValue::Bool(false),
            Some(_) => EcmaValue::Bool(true),
        };
    }
    EcmaValue::Bool(to_float_point(left) >= to_float_point(right))
}

comparison_item!(
    LtActionItem,
    PRECEDENCE_RELATIONAL,
    BinaryOperator::LessThan,
    None,
    None,
    lt_result,
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![alloc_source_box_current(Box::new(ActionLess2::new()))],
    v2,
    "Less than (Java `LtActionItem`)."
);
comparison_item_plain!(
    LeActionItem,
    PRECEDENCE_RELATIONAL,
    BinaryOperator::LessThanEqual,
    None,
    None,
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| {
        Some(match ecma_compare(left, right) {
            None => EcmaValue::Undefined,
            Some(1) => EcmaValue::Bool(false),
            Some(_) => EcmaValue::Bool(true),
        })
    },
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![
        alloc_source_box_current(Box::new(ActionGreater::new())),
        alloc_source_box_current(Box::new(ActionNot::new())),
    ],
    plain,
    "Less or equals (Java `LeActionItem`)."
);
comparison_item_plain!(
    GtActionItem,
    PRECEDENCE_RELATIONAL,
    BinaryOperator::GreaterThan,
    None,
    None,
    |left: &EcmaValue, right: &EcmaValue, _v2: bool| {
        Some(match ecma_compare(left, right) {
            None => EcmaValue::Undefined,
            Some(1) => EcmaValue::Bool(true),
            Some(_) => EcmaValue::Bool(false),
        })
    },
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![alloc_source_box_current(Box::new(ActionGreater::new()))],
    plain,
    "Greater than (Java `GtActionItem`)."
);
comparison_item!(
    GeActionItem,
    PRECEDENCE_RELATIONAL,
    BinaryOperator::GreaterThanEqual,
    None,
    None,
    ge_result,
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![alloc_source_box_current(Box::new(ActionLess2::new()))],
    v2,
    "Greater or equals (Java `GeActionItem`)."
);

impl LtActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> ItemId {
        alloc_current(Box::new(GeActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.bin.left_side,
            self.bin.right_side,
            self.version2,
        )))
    }
}

impl LeActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> ItemId {
        alloc_current(Box::new(GtActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.bin.left_side,
            self.bin.right_side,
        )))
    }
}

impl GtActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> ItemId {
        alloc_current(Box::new(LeActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.bin.left_side,
            self.bin.right_side,
        )))
    }
}

impl GeActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> ItemId {
        alloc_current(Box::new(LtActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            self.bin.left_side,
            self.bin.right_side,
            self.version2,
        )))
    }
}

impl LogicalOpItem for LtActionItem {
    fn invert(&self, _src: Option<SourceId>, _self_id: ItemId) -> ItemId {
        self.invert_item()
    }
}

impl LogicalOpItem for GtActionItem {
    fn invert(&self, _src: Option<SourceId>, _self_id: ItemId) -> ItemId {
        self.invert_item()
    }
}

impl LogicalOpItem for LeActionItem {
    fn invert(&self, _src: Option<SourceId>, _self_id: ItemId) -> ItemId {
        self.invert_item()
    }
}

impl Inverted for LeActionItem {
    fn invert(&self, _src: Option<SourceId>, _self_id: ItemId) -> ItemId {
        self.invert_item()
    }
}

impl LogicalOpItem for GeActionItem {
    fn invert(&self, _src: Option<SourceId>, _self_id: ItemId) -> ItemId {
        self.invert_item()
    }
}

impl Inverted for GeActionItem {
    fn invert(&self, _src: Option<SourceId>, _self_id: ItemId) -> ItemId {
        self.invert_item()
    }
}
