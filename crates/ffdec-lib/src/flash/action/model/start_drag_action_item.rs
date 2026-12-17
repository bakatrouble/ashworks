// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.StartDragActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! dropped; a missing constrain result keeps the
//! constraints (Java `Double.compare` on a null result
//! would NPE).

use std::any::Any;
use std::rc::Rc;

use crate::flash::ecma::to_number_as2;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::true_item::TrueItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use super::direct_value_action_item::DirectValueActionItem;

/// Start drag (Java `StartDragActionItem`).
#[derive(Debug)]
pub struct StartDragActionItem {
    action_item: ActionItemBase,
    /// Target operand (Java `target`).
    pub target: Box<dyn GraphTargetItem>,
    /// Lock-center operand (Java `lockCenter`).
    pub lock_center: Box<dyn GraphTargetItem>,
    /// Constrain operand (Java `constrain`).
    pub constrain: Box<dyn GraphTargetItem>,
    /// Constraint bounds (Java `x1`/`y1`/`x2`/`y2`).
    pub x1: Box<dyn GraphTargetItem>,
    /// Constraint bounds (Java `x1`/`y1`/`x2`/`y2`).
    pub y1: Box<dyn GraphTargetItem>,
    /// Constraint bounds (Java `x1`/`y1`/`x2`/`y2`).
    pub x2: Box<dyn GraphTargetItem>,
    /// Constraint bounds (Java `x1`/`y1`/`x2`/`y2`).
    pub y2: Box<dyn GraphTargetItem>,
}

impl Clone for StartDragActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            target: self.target.clone_box(),
            lock_center: self.lock_center.clone_box(),
            constrain: self.constrain.clone_box(),
            x1: self.x1.clone_box(),
            y1: self.y1.clone_box(),
            x2: self.x2.clone_box(),
            y2: self.y2.clone_box(),
        }
    }
}

impl StartDragActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the Java constructor arity"
    )]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        target: Box<dyn GraphTargetItem>,
        lock_center: Box<dyn GraphTargetItem>,
        constrain: Box<dyn GraphTargetItem>,
        x1: Box<dyn GraphTargetItem>,
        y1: Box<dyn GraphTargetItem>,
        x2: Box<dyn GraphTargetItem>,
        y2: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            target,
            lock_center,
            constrain,
            x1,
            y1,
            x2,
            y2,
        }
    }
}

impl GraphTargetItem for StartDragActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.target.as_ref());
        visitor.visit(self.lock_center.as_ref());
        visitor.visit(self.constrain.as_ref());
        visitor.visit(self.x1.as_ref());
        visitor.visit(self.y1.as_ref());
        visitor.visit(self.x2.as_ref());
        visitor.visit(self.y2.as_ref());
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret: Vec<GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(GraphSourceItemPos::new(src.clone(), self.get_pos()));
        }
        ret.extend(
            self.base()
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos)),
        );
        for child in [
            self.target.as_ref(),
            self.lock_center.as_ref(),
            self.constrain.as_ref(),
            self.x1.as_ref(),
            self.y1.as_ref(),
            self.x2.as_ref(),
            self.y2.as_ref(),
        ] {
            ret.extend(child.get_needed_sources());
        }
        ret
    }

    fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        let literal_constrain = self
            .constrain
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some()
            || self.constrain.as_any().downcast_ref::<TrueItem>().is_some()
            || self
                .constrain
                .as_any()
                .downcast_ref::<FalseItem>()
                .is_some();
        // Java Double.compare(result, 0) == 0 (so
        // -0.0 does not count as zero).
        let constrain_zero = literal_constrain
            && self
                .constrain
                .get_result()
                .is_some_and(|result| to_number_as2(&result).to_bits() == 0.0f64.to_bits());
        writer.append("startDrag");
        writer.append("(");
        self.target.append_to(writer, local_data);
        writer.append(",");
        self.lock_center.append_to(writer, local_data);
        if !constrain_zero {
            writer.append(",");
            self.x1.append_to(writer, local_data);
            writer.append(",");
            self.y1.append_to(writer, local_data);
            writer.append(",");
            self.x2.append_to(writer, local_data);
            writer.append(",");
            self.y2.append_to(writer, local_data);
        }
        writer.append(")");
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<StartDragActionItem>() {
            Some(other_item) => {
                self.target.item_equals(other_item.target.as_ref())
                    && self
                        .lock_center
                        .item_equals(other_item.lock_center.as_ref())
                    && self.constrain.item_equals(other_item.constrain.as_ref())
                    && self.x1.item_equals(other_item.x1.as_ref())
                    && self.y1.item_equals(other_item.y1.as_ref())
                    && self.x2.item_equals(other_item.x2.as_ref())
                    && self.y2.item_equals(other_item.y2.as_ref())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<StartDragActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.target.as_ref(), other_item.target.as_ref())
                    && objects_value_equals(
                        self.lock_center.as_ref(),
                        other_item.lock_center.as_ref(),
                    )
                    && objects_value_equals(self.constrain.as_ref(), other_item.constrain.as_ref())
                    && objects_value_equals(self.x1.as_ref(), other_item.x1.as_ref())
                    && objects_value_equals(self.y1.as_ref(), other_item.y1.as_ref())
                    && objects_value_equals(self.x2.as_ref(), other_item.x2.as_ref())
                    && objects_value_equals(self.y2.as_ref(), other_item.y2.as_ref())
            }
            None => false,
        }
    }
}

impl ActionItem for StartDragActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for StartDragActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
