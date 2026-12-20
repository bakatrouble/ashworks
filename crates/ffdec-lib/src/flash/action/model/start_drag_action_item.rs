// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.StartDragActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110); a missing constrain result keeps the
//! constraints (Java `Double.compare` on a null result
//! would NPE).

use std::any::Any;
use std::rc::Rc;

use crate::flash::ecma::to_number_as2;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::true_item::TrueItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

fn opt_item_equals(a: Option<&dyn GraphTargetItem>, b: Option<&dyn GraphTargetItem>) -> bool {
    match (a, b) {
        (Some(left), Some(right)) => left.item_equals(right),
        (None, None) => true,
        _ => false,
    }
}

fn opt_value_equals(a: Option<&dyn GraphTargetItem>, b: Option<&dyn GraphTargetItem>) -> bool {
    match (a, b) {
        (Some(left), Some(right)) => objects_value_equals(left, right),
        (None, None) => true,
        _ => false,
    }
}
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
    /// (Java field; absent when unconstrained).
    pub x1: Option<Box<dyn GraphTargetItem>>,
    /// Constraint bounds (Java `x1`/`y1`/`x2`/`y2`).
    /// (Java field; absent when unconstrained).
    pub y1: Option<Box<dyn GraphTargetItem>>,
    /// Constraint bounds (Java `x1`/`y1`/`x2`/`y2`).
    /// (Java field; absent when unconstrained).
    pub x2: Option<Box<dyn GraphTargetItem>>,
    /// Constraint bounds (Java `x1`/`y1`/`x2`/`y2`).
    /// (Java field; absent when unconstrained).
    pub y2: Option<Box<dyn GraphTargetItem>>,
}

impl Clone for StartDragActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            target: self.target.clone_box(),
            lock_center: self.lock_center.clone_box(),
            constrain: self.constrain.clone_box(),
            x1: self.x1.as_ref().map(|item| item.clone_box()),
            y1: self.y1.as_ref().map(|item| item.clone_box()),
            x2: self.x2.as_ref().map(|item| item.clone_box()),
            y2: self.y2.as_ref().map(|item| item.clone_box()),
        }
    }
}

impl StartDragActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the Java constructor arity"
    )]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        target: Box<dyn GraphTargetItem>,
        lock_center: Box<dyn GraphTargetItem>,
        constrain: Box<dyn GraphTargetItem>,
        x1: Option<Box<dyn GraphTargetItem>>,
        y1: Option<Box<dyn GraphTargetItem>>,
        x2: Option<Box<dyn GraphTargetItem>>,
        y2: Option<Box<dyn GraphTargetItem>>,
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
        if self.x1.is_some() {
            for item in [
                self.x1.as_ref(),
                self.y1.as_ref(),
                self.x2.as_ref(),
                self.y2.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                visitor.visit(item.as_ref());
            }
        }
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
        ] {
            ret.extend(child.get_needed_sources());
        }
        for item in [
            self.x1.as_ref(),
            self.y1.as_ref(),
            self.x2.as_ref(),
            self.y2.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            ret.extend(item.get_needed_sources());
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as2::Tokens::new();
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
        out.append("startDrag");
        out.append("(");
        out.append(self.target.tokens(local_data).into_as2());
        out.append(",");
        out.append(self.lock_center.tokens(local_data).into_as2());
        if !constrain_zero {
            for item in [
                self.x1.as_ref(),
                self.y1.as_ref(),
                self.x2.as_ref(),
                self.y2.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                out.append(",");
                out.append(item.tokens(local_data).into_as2());
            }
        }
        out.append(")");
        ItemTokens::As2(out)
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
                    && opt_item_equals(self.x1.as_deref(), other_item.x1.as_deref())
                    && opt_item_equals(self.y1.as_deref(), other_item.y1.as_deref())
                    && opt_item_equals(self.x2.as_deref(), other_item.x2.as_deref())
                    && opt_item_equals(self.y2.as_deref(), other_item.y2.as_deref())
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
                    && opt_value_equals(self.x1.as_deref(), other_item.x1.as_deref())
                    && opt_value_equals(self.y1.as_deref(), other_item.y1.as_deref())
                    && opt_value_equals(self.x2.as_deref(), other_item.x2.as_deref())
                    && opt_value_equals(self.y2.as_deref(), other_item.y2.as_deref())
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
