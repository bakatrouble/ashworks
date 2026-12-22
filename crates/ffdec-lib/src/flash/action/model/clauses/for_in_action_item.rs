// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.ForInActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: writer formatting flags
//! dropped; `labelUsed` (mutated by Java's `appendTo`
//! on the NulWriter path) is a `Cell` here; the
//! set-type `getObject` dispatch covers the ported
//! set-type items.

use std::any::Any;
use std::cell::Cell;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{ActionItem, ActionItemBase, strip_quotes_tokens};
use super::super::define_local_action_item::DefineLocalActionItem;
use super::super::get_variable_action_item::GetVariableActionItem;
use super::super::post_increment_action_item::{PostDecrementActionItem, PostIncrementActionItem};
use super::super::set_member_action_item::SetMemberActionItem;
use super::super::set_property_action_item::SetPropertyActionItem;
use super::super::set_type_action_item::SetTypeActionItem;
use super::super::set_variable_action_item::SetVariableActionItem;
use super::super::store_register_action_item::StoreRegisterActionItem;
use super::loop_action_item::LoopActionItemBase;

/// Object form of a set-type item (Java
/// `((SetTypeActionItem) variableName).getObject()` over
/// the ported set-type items).
fn set_type_object(
    item_id: crate::graph::item_arena::ItemId,
) -> Option<crate::graph::item_arena::ItemId> {
    crate::graph::item_arena::with_item(item_id, |item| {
        let any = item.as_any();
        if let Some(value) = any.downcast_ref::<StoreRegisterActionItem>() {
            return Some(value.get_object());
        }
        if let Some(value) = any.downcast_ref::<SetVariableActionItem>() {
            return Some(value.get_object());
        }
        if let Some(value) = any.downcast_ref::<SetMemberActionItem>() {
            return Some(value.get_object());
        }
        if let Some(value) = any.downcast_ref::<SetPropertyActionItem>() {
            return Some(value.get_object());
        }
        if let Some(value) = any.downcast_ref::<DefineLocalActionItem>() {
            return Some(value.get_object());
        }
        if let Some(value) = any.downcast_ref::<PostIncrementActionItem>() {
            return Some(value.get_object());
        }
        if let Some(value) = any.downcast_ref::<PostDecrementActionItem>() {
            return Some(value.get_object());
        }
        None
    })
    .flatten()
}

/// For-in clause (Java `ForInActionItem`).
#[derive(Debug)]
pub struct ForInActionItem {
    loop_base: LoopActionItemBase,
    /// Loop variable item (Java `variableName`).
    pub variable_name: crate::graph::item_arena::ItemId,
    /// Enumerated object (Java `enumVariable`).
    pub enum_variable: crate::graph::item_arena::ItemId,
    /// Body commands (Java `commands`).
    pub commands: Vec<ItemId>,
    label_used: Cell<bool>,
}

impl ForInActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            variable_name: arena.copy_subtree(self.variable_name),
            enum_variable: arena.copy_subtree(self.enum_variable),
            commands: self
                .commands
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            label_used: self.label_used.clone(),
        }
    }
}

impl ForInActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            variable_name: self.variable_name,
            enum_variable: self.enum_variable,
            commands: self.commands.clone(),
            label_used: self.label_used.clone(),
        }
    }
}

impl ForInActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        loop_ref: LoopRef,
        variable_name: crate::graph::item_arena::ItemId,
        enum_variable: crate::graph::item_arena::ItemId,
        commands: Vec<ItemId>,
    ) -> Self {
        Self {
            loop_base: LoopActionItemBase::new(instruction, line_start_ins, loop_ref),
            variable_name,
            enum_variable,
            commands,
            label_used: Cell::new(false),
        }
    }

    /// Whether the loop label was used (Java
    /// `labelUsed`).
    #[must_use]
    pub fn label_used(&self) -> bool {
        self.label_used.get()
    }

    /// Loop id (Java `loop.loopId`).
    #[must_use]
    pub fn loop_id(&self) -> i64 {
        self.loop_base.loop_ref.borrow().id
    }
}

impl GraphTargetItem for ForInActionItem {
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
        self.loop_base.target_base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.loop_base.target_base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.variable_name);
        visitor.visit(self.enum_variable);
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.commands {
                visitor.visit(*id);
            }
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let label_toks: String = if self.label_used.get() {
            let loop_id = self.loop_base.loop_ref.borrow().id;
            format!("{}:", i32::try_from(loop_id).unwrap_or(i32::MAX))
        } else {
            String::new()
        };
        let var_toks: String =
            set_type_object(self.variable_name).map_or_else(String::new, |object_item| {
                let is_define_register = crate::graph::unit_arena::must_rc(self.variable_name)
                    .as_any()
                    .downcast_ref::<StoreRegisterActionItem>()
                    .is_some_and(|item| item.define);
                crate::graph::item_arena::with_item_mut(object_item, |item| {
                    if let Some(variable) =
                        item.as_any_mut().downcast_mut::<GetVariableActionItem>()
                    {
                        variable.print_obfuscated_name = true;
                    }
                });
                let object_toks = strip_quotes_tokens(
                    &**crate::graph::unit_arena::must_rc(object_item),
                    local_data,
                )
                .render_as2();
                if is_define_register {
                    format!("var {object_toks}")
                } else {
                    object_toks
                }
            });
        let enum_toks = crate::graph::item_arena::with_item(self.enum_variable, |item| {
            item.tokens(local_data).render_as2()
        })
        .unwrap_or_default();
        let enum_toks: String = if crate::graph::item_arena::with_item(self.enum_variable, |item| {
            item.get_precedence()
        })
        .unwrap_or_default()
            > PRECEDENCE_PRIMARY
        {
            format!("({enum_toks})")
        } else {
            enum_toks
        };
        let commands_toks: Vec<String> = match current_arena() {
            Some(_arena) => self
                .commands
                .iter()
                .map(|id| {
                    crate::graph::graph_target_item::semicoloned_tokens(*id, local_data)
                        .render_as2()
                })
                .collect(),
            None => Vec::new(),
        };
        let body_text = crate::graph::item_tokens::braced_text(&commands_toks.join("\n"));
        let for_text = format!("for({var_toks} in {enum_toks}) {body_text}");
        if label_toks.is_empty() {
            ItemTokens::literal_as2(&for_text)
        } else {
            ItemTokens::literal_as2(&format!("{label_toks}\n{for_text}"))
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

impl ActionItem for ForInActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.loop_base.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.loop_base.action_item
    }
}

impl SimpleValue for ForInActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for ForInActionItem {
    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        vec![self.commands.clone()]
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        vec![&mut self.commands]
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        vec![&self.commands]
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        collect_continues(&self.commands)
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        collect_breaks(&self.commands)
    }
}
