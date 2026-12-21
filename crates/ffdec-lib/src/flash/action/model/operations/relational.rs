// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the relational AS2 operations:
//! `LtActionItem`, `LeActionItem`, `GtActionItem`,
//! `GeActionItem` (split of the `operations` package
//! module; shared macro and deviations in
//! `comparisons`).

use std::any::Any;

use crate::flash::EcmaValue;
use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::ecma::{ecma_compare, to_float_point};
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_RELATIONAL, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::binary_op::BinaryOp;
use crate::graph::model::binary_op_item::BinaryOpItemBase;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::logical_op_item::LogicalOpItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::comparison_macro::comparison_item;
use super::inverted::Inverted;

#[expect(
    clippy::unnecessary_wraps,
    reason = "uniform result-closure signature: the macro result hook returns Option for no-result items"
)]
pub(crate) fn lt_result(left: &EcmaValue, right: &EcmaValue, version2: bool) -> Option<EcmaValue> {
    if version2 {
        return Some(match ecma_compare(left, right) {
            None => EcmaValue::Undefined,
            Some(-1) => EcmaValue::Bool(true),
            Some(_) => EcmaValue::Bool(false),
        });
    }
    Some(EcmaValue::Bool(
        to_float_point(left) < to_float_point(right),
    ))
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "uniform result-closure signature: the macro result hook returns Option for no-result items"
)]
fn ge_result(left: &EcmaValue, right: &EcmaValue, version2: bool) -> Option<EcmaValue> {
    if version2 {
        return Some(match ecma_compare(left, right) {
            None => EcmaValue::Undefined,
            Some(-1) => EcmaValue::Bool(false),
            Some(_) => EcmaValue::Bool(true),
        });
    }
    Some(EcmaValue::Bool(
        to_float_point(left) >= to_float_point(right),
    ))
}

comparison_item!(
    LtActionItem,
    PRECEDENCE_RELATIONAL,
    "<",
    None,
    None,
    lt_result,
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![crate::graph::unit_arena::alloc_source_box_current(
        Box::new(crate::flash::action::swf5::ActionLess2::new())
    )],
    v2,
    "Less than (Java `LtActionItem`)."
);
comparison_item!(
    LeActionItem,
    PRECEDENCE_RELATIONAL,
    "<=",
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
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf6::ActionGreater::new()
        )),
        crate::graph::unit_arena::alloc_source_box_current(Box::new(
            crate::flash::action::swf4::ActionNot::new()
        )),
    ],
    plain,
    "Less or equals (Java `LeActionItem`)."
);
comparison_item!(
    GtActionItem,
    PRECEDENCE_RELATIONAL,
    ">",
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
    vec![crate::graph::unit_arena::alloc_source_box_current(
        Box::new(crate::flash::action::swf6::ActionGreater::new())
    )],
    plain,
    "Greater than (Java `GtActionItem`)."
);
comparison_item!(
    GeActionItem,
    PRECEDENCE_RELATIONAL,
    ">=",
    None,
    None,
    ge_result,
    |bin: &BinaryOpItemBase| bin.is_compile_time(),
    vec![crate::graph::unit_arena::alloc_source_box_current(
        Box::new(crate::flash::action::swf5::ActionLess2::new())
    )],
    v2,
    "Greater or equals (Java `GeActionItem`)."
);

impl LtActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(GeActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            crate::graph::item_arena::clone_id(self.bin.left_side),
            crate::graph::item_arena::clone_id(self.bin.right_side),
            self.version2,
        )))
    }
}

impl LeActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(GtActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            crate::graph::item_arena::clone_id(self.bin.left_side),
            crate::graph::item_arena::clone_id(self.bin.right_side),
        )))
    }
}

impl GtActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(LeActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            crate::graph::item_arena::clone_id(self.bin.left_side),
            crate::graph::item_arena::clone_id(self.bin.right_side),
        )))
    }
}

impl GeActionItem {
    /// Inverted form (Java `invert`).
    #[must_use]
    pub fn invert_item(&self) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(Box::new(LtActionItem::new(
            self.get_src(),
            self.get_line_start_item(),
            crate::graph::item_arena::clone_id(self.bin.left_side),
            crate::graph::item_arena::clone_id(self.bin.right_side),
            self.version2,
        )))
    }
}

impl LogicalOpItem for LtActionItem {
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.invert_item()
    }
}

impl LogicalOpItem for GtActionItem {
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.invert_item()
    }
}

impl LogicalOpItem for LeActionItem {
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.invert_item()
    }
}

impl Inverted for LeActionItem {
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.invert_item()
    }
}

impl LogicalOpItem for GeActionItem {
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.invert_item()
    }
}

impl Inverted for GeActionItem {
    fn invert(
        &self,
        _src: Option<crate::graph::item_arena::SourceId>,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.invert_item()
    }
}
