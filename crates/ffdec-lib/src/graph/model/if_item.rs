// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.IfItem`.
//! Formatting checks (`spaceBeforeParenthesesIfParentheses`,
//! `beginBlockOnNewLine`) deferred with `CodeFormatting`: the
//! else-branch separator below follows the Java else path
//! (single space) until formatting lands.

use std::any::Any;
use std::rc::Rc;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// If statement (Java `IfItem`).
#[derive(Debug)]
pub struct IfItem {
    base: TargetBase,
    /// Expression (Java `expression`).
    pub expression: ItemId,
    /// On true (Java `onTrue`).
    pub on_true: Vec<ItemId>,
    /// On false (Java `onFalse`).
    pub on_false: Vec<ItemId>,
    /// Decision part (Java `decisionPart`).
    pub decision_part: Option<GraphPartRef>,
    /// On true part (Java `onTruePart`).
    pub on_true_part: Option<GraphPartRef>,
    /// On false part (Java `onFalsePart`).
    pub on_false_part: Option<GraphPartRef>,
}

impl IfItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            expression: arena.copy_subtree(self.expression),
            on_true: self
                .on_true
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            on_false: self
                .on_false
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            decision_part: self.decision_part.clone(),
            on_true_part: self.on_true_part.clone(),
            on_false_part: self.on_false_part.clone(),
        }
    }
}

impl IfItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            expression: self.expression,
            on_true: self.on_true.clone(),
            on_false: self.on_false.clone(),
            decision_part: self.decision_part.clone(),
            on_true_part: self.on_true_part.clone(),
            on_false_part: self.on_false_part.clone(),
        }
    }
}

impl IfItem {
    /// Constructs an if item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        expression: ItemId,
        on_true: Vec<ItemId>,
        on_false: Vec<ItemId>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, NOPRECEDENCE, None),
            expression,
            on_true,
            on_false,
            decision_part: None,
            on_true_part: None,
            on_false_part: None,
        }
    }
}

impl SimpleValue for IfItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for IfItem {
    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        vec![self.on_true.clone(), self.on_false.clone()]
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        vec![&mut self.on_true, &mut self.on_false]
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        vec![&self.on_true, &self.on_false]
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        let mut ret = collect_continues(&self.on_true);
        ret.extend(collect_continues(&self.on_false));
        ret
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        let mut ret = collect_breaks(&self.on_true);
        ret.extend(collect_breaks(&self.on_false));
        ret
    }
}

impl GraphTargetItem for IfItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn is_compile_time(&self) -> bool {
        current_arena().is_some_and(|arena| arena.borrow().get(self.expression).is_compile_time())
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(_arena) = current_arena() {
            visitor.visit(self.expression);
        }
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.on_true {
                visitor.visit(*id);
            }
        }
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.on_false {
                visitor.visit(*id);
            }
        }
    }

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(_arena) = current_arena() {
            visitor.visit(self.expression);
        }
    }

    fn needs_semicolon(&self) -> bool {
        false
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
