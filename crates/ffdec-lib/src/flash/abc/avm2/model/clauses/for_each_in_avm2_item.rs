// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.clauses.ForEachInAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`; the
//! parenthesis-spacing format flag has no plain-core
//! writer hook and defaults Java-false.)

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::loop_item::{LoopItem, LoopItemBase};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use crate::flash::abc::avm2::model::in_avm2_item::InAvm2Item;

/// for each loop item (Java `ForEachInAVM2Item`).
#[derive(Debug)]
pub struct ForEachInAvm2Item {
    loop_base: LoopItemBase,
    /// Expression (Java `expression`).
    pub expression: Box<InAvm2Item>,
    /// Commands (Java `commands`; nullable in Java).
    pub commands: Option<Vec<ItemId>>,
    label_used: Cell<bool>,
}

impl ForEachInAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            expression: Box::new(self.expression.arena_copy_mapped(arena)),
            commands: self
                .commands
                .as_ref()
                .map(|v| v.iter().map(|id| arena.copy_subtree(*id)).collect()),
            label_used: self.label_used.clone(),
        }
    }
}

impl ForEachInAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            expression: Box::new(self.expression.arena_copy()),
            commands: self.commands.clone(),
            label_used: self.label_used.clone(),
        }
    }
}

impl ForEachInAvm2Item {
    /// Constructs the item (Java constructor; the
    /// commented-out first-command rewrite in Java is
    /// not ported, matching upstream).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        loop_: LoopRef,
        expression: Box<InAvm2Item>,
        commands: Option<Vec<ItemId>>,
    ) -> Self {
        Self::new_with_src(
            instruction.map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
            line_start_ins.map(|ins| crate::graph::unit_arena::alloc_source_current(ins)),
            loop_,
            expression,
            commands,
        )
    }

    /// Constructs the item from untyped sources (Java
    /// constructor takes `GraphSourceItem`; used when
    /// replacing a `WhileItem`, whose sources are untyped).
    #[must_use]
    pub fn new_with_src(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        loop_: LoopRef,
        expression: Box<InAvm2Item>,
        commands: Option<Vec<ItemId>>,
    ) -> Self {
        Self {
            loop_base: LoopItemBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction,
                line_start_ins,
                loop_,
            ),
            expression,
            commands,
            label_used: Cell::new(false),
        }
    }

    /// Shared loop state.
    pub fn loop_base(&self) -> &LoopItemBase {
        &self.loop_base
    }

    /// Whether the loop label was used (Java `labelUsed` flag).
    #[must_use]
    pub fn label_used(&self) -> bool {
        self.label_used.get()
    }
}

impl LoopItem for ForEachInAvm2Item {
    fn loop_ref(&self) -> &LoopRef {
        &self.loop_base.loop_
    }

    fn has_base_body(&self) -> bool {
        true
    }

    fn get_base_body_commands(&self) -> Option<Vec<ItemId>> {
        self.commands.clone()
    }
}

impl Block for ForEachInAvm2Item {
    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        let mut ret = Vec::new();
        if let Some(commands) = &self.commands {
            ret.push(commands.clone());
        }
        ret
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        let mut ret: Vec<&mut Vec<ItemId>> = Vec::new();
        if let Some(commands) = &mut self.commands {
            ret.push(commands);
        }
        ret
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        let mut ret: Vec<&Vec<ItemId>> = Vec::new();
        if let Some(commands) = &self.commands {
            ret.push(commands);
        }
        ret
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        self.commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_continues(commands))
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        self.commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_breaks(commands))
    }
}

impl GraphTargetItem for ForEachInAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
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
        self.loop_base.base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.loop_base.base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(crate::graph::item_arena::alloc_current(Box::new(
            (*self.expression).arena_copy(),
        )));
        if let Some(commands) = &self.commands
            && let Some(arena) = current_arena()
        {
            let _arena = arena.borrow();
            for id in commands {
                visitor.visit(*id);
            }
        }
    }

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(crate::graph::item_arena::alloc_current(Box::new(
            (*self.expression).arena_copy(),
        )));
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let label_toks: String = if self.label_used.get() {
            format!("{}:", self.loop_base.loop_id())
        } else {
            String::new()
        };
        let commands: &[ItemId] = self.commands.as_deref().unwrap_or(&[]);
        let body_toks =
            crate::graph::graph_target_item::block_tokens_ids(local_data, commands, None)
                .render_as3();
        let expr_text = self.expression.tokens(local_data).render_as3();
        let for_toks = format!("for each({expr_text}) {body_toks}");
        if label_toks.is_empty() {
            ItemTokens::literal_as3(&for_toks)
        } else {
            ItemTokens::literal_as3(&format!("{label_toks}\n{for_toks}"))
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

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<ForEachInAvm2Item>()
            .is_some_and(|other_item| {
                crate::graph::graph_target_item::objects_value_equals(
                    crate::graph::item_arena::alloc_current(Box::new(
                        (*self.expression).arena_copy(),
                    )),
                    crate::graph::item_arena::alloc_current(Box::new(
                        (*other_item.expression).arena_copy(),
                    )),
                )
            })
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

impl SimpleValue for ForEachInAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
