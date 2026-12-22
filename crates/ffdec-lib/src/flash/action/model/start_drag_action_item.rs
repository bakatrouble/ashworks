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

use crate::flash::ecma::to_number_as2;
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

fn opt_item_equals(
    a: Option<crate::graph::item_arena::ItemId>,
    b: Option<crate::graph::item_arena::ItemId>,
) -> bool {
    match (a, b) {
        (Some(left), Some(right)) => crate::graph::item_arena::with_item(left, |l| {
            l.item_equals(&crate::graph::unit_arena::must_rc(right))
        })
        .unwrap_or_default(),
        (None, None) => true,
        _ => false,
    }
}

fn opt_value_equals(
    a: Option<crate::graph::item_arena::ItemId>,
    b: Option<crate::graph::item_arena::ItemId>,
) -> bool {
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
    pub target: crate::graph::item_arena::ItemId,
    /// Lock-center operand (Java `lockCenter`).
    pub lock_center: crate::graph::item_arena::ItemId,
    /// Constrain operand (Java `constrain`).
    pub constrain: crate::graph::item_arena::ItemId,
    /// Constraint bounds (Java `x1`/`y1`/`x2`/`y2`).
    /// (Java field; absent when unconstrained).
    pub x1: Option<crate::graph::item_arena::ItemId>,
    /// Constraint bounds (Java `x1`/`y1`/`x2`/`y2`).
    /// (Java field; absent when unconstrained).
    pub y1: Option<crate::graph::item_arena::ItemId>,
    /// Constraint bounds (Java `x1`/`y1`/`x2`/`y2`).
    /// (Java field; absent when unconstrained).
    pub x2: Option<crate::graph::item_arena::ItemId>,
    /// Constraint bounds (Java `x1`/`y1`/`x2`/`y2`).
    /// (Java field; absent when unconstrained).
    pub y2: Option<crate::graph::item_arena::ItemId>,
}

impl StartDragActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            target: arena.copy_subtree(self.target),
            lock_center: arena.copy_subtree(self.lock_center),
            constrain: arena.copy_subtree(self.constrain),
            x1: self.x1.map(|id| arena.copy_subtree(id)),
            y1: self.y1.map(|id| arena.copy_subtree(id)),
            x2: self.x2.map(|id| arena.copy_subtree(id)),
            y2: self.y2.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl StartDragActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            target: self.target,
            lock_center: self.lock_center,
            constrain: self.constrain,
            x1: self.x1,
            y1: self.y1,
            x2: self.x2,
            y2: self.y2,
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
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        target: crate::graph::item_arena::ItemId,
        lock_center: crate::graph::item_arena::ItemId,
        constrain: crate::graph::item_arena::ItemId,
        x1: Option<crate::graph::item_arena::ItemId>,
        y1: Option<crate::graph::item_arena::ItemId>,
        x2: Option<crate::graph::item_arena::ItemId>,
        y2: Option<crate::graph::item_arena::ItemId>,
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

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.target);
        visitor.visit(self.lock_center);
        visitor.visit(self.constrain);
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
                visitor.visit(*item);
            }
        }
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret: Vec<GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(GraphSourceItemPos::new(*src, self.get_pos()));
        }
        ret.extend(
            self.base()
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item, pos.pos)),
        );
        for child in [
            &**crate::graph::unit_arena::must_rc(self.target),
            &**crate::graph::unit_arena::must_rc(self.lock_center),
            &**crate::graph::unit_arena::must_rc(self.constrain),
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
            ret.extend(
                crate::graph::item_arena::with_item(*item, |item| item.get_needed_sources())
                    .unwrap_or_default(),
            );
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let literal_constrain = crate::graph::unit_arena::must_rc(self.constrain)
            .as_any()
            .downcast_ref::<DirectValueActionItem>()
            .is_some()
            || crate::graph::unit_arena::must_rc(self.constrain)
                .as_any()
                .downcast_ref::<TrueItem>()
                .is_some()
            || crate::graph::unit_arena::must_rc(self.constrain)
                .as_any()
                .downcast_ref::<FalseItem>()
                .is_some();
        // Java Double.compare(result, 0) == 0 (so
        // -0.0 does not count as zero).
        let constrain_zero = literal_constrain
            && crate::graph::item_arena::with_item(self.constrain, |item| {
                item.get_result()
                    .is_some_and(|result| to_number_as2(&result).to_bits() == 0.0f64.to_bits())
            })
            .unwrap_or_default();
        let mut args_toks: Vec<String> = vec![
            crate::graph::item_arena::with_item(self.target, |item| {
                item.tokens(local_data).render_as2()
            })
            .unwrap_or_default(),
            crate::graph::item_arena::with_item(self.lock_center, |item| {
                item.tokens(local_data).render_as2()
            })
            .unwrap_or_default(),
        ];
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
                args_toks.push(
                    crate::graph::item_arena::with_item(*item, |item| item.tokens(local_data))
                        .unwrap_or_default()
                        .render_as2(),
                );
            }
        }
        ItemTokens::literal_as2(&format!("startDrag({})", args_toks.join(",")))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<StartDragActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.target, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.target))
                })
                .unwrap_or_default()
                    && crate::graph::item_arena::with_item(self.lock_center, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(other_item.lock_center))
                    })
                    .unwrap_or_default()
                    && crate::graph::item_arena::with_item(self.constrain, |item| {
                        item.item_equals(&crate::graph::unit_arena::must_rc(other_item.constrain))
                    })
                    .unwrap_or_default()
                    && opt_item_equals(self.x1, other_item.x1)
                    && opt_item_equals(self.y1, other_item.y1)
                    && opt_item_equals(self.x2, other_item.x2)
                    && opt_item_equals(self.y2, other_item.y2)
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<StartDragActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.target, other_item.target)
                    && objects_value_equals(self.lock_center, other_item.lock_center)
                    && objects_value_equals(self.constrain, other_item.constrain)
                    && opt_value_equals(self.x1, other_item.x1)
                    && opt_value_equals(self.y1, other_item.y1)
                    && opt_value_equals(self.x2, other_item.x2)
                    && opt_value_equals(self.y2, other_item.y2)
            }
            None => false,
        }
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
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
