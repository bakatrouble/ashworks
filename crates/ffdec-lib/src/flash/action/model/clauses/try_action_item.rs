// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.TryActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: writer formatting flags
//! dropped; catch scope shadowing runs on a cloned
//! `LocalData`; absent command lists print no block
//! (Java passes them to `appendBlock`).

use std::any::Any;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{
    ActionItem, ActionItemBase, append_no_quotes_tokens, is_valid_name, print_identifier,
    strip_quotes_tokens, to_string_no_quotes_text,
};

fn clone_list(list: &[ItemId]) -> Vec<ItemId> {
    list.to_vec()
}

/// Try/catch/finally clause (Java `TryActionItem`).
#[derive(Debug)]
pub struct TryActionItem {
    action_item: ActionItemBase,
    /// Try body (Java `tryCommands`).
    pub try_commands: Option<Vec<ItemId>>,
    /// Catch parameter names (Java
    /// `catchExceptionNames`).
    pub catch_exception_names: Vec<ItemId>,
    /// Catch parameter types (Java
    /// `catchExceptionTypes`).
    pub catch_exception_types: Vec<Option<ItemId>>,
    /// Catch bodies (Java `catchCommands`).
    pub catch_commands: Vec<Vec<ItemId>>,
    /// Finally body (Java `finallyCommands`).
    pub finally_commands: Option<Vec<ItemId>>,
}

impl TryActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            try_commands: self
                .try_commands
                .as_ref()
                .map(|v| v.iter().map(|id| arena.copy_subtree(*id)).collect()),
            catch_exception_names: self
                .catch_exception_names
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            catch_exception_types: self
                .catch_exception_types
                .iter()
                .map(|o| o.map(|id| arena.copy_subtree(id)))
                .collect(),
            catch_commands: self
                .catch_commands
                .iter()
                .map(|v| v.iter().map(|id| arena.copy_subtree(*id)).collect())
                .collect(),
            finally_commands: self
                .finally_commands
                .as_ref()
                .map(|v| v.iter().map(|id| arena.copy_subtree(*id)).collect()),
        }
    }
}

impl TryActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            try_commands: self.try_commands.clone(),
            catch_exception_names: self.catch_exception_names.clone(),
            catch_exception_types: self.catch_exception_types.clone(),
            catch_commands: self.catch_commands.clone(),
            finally_commands: self.finally_commands.clone(),
        }
    }
}

impl TryActionItem {
    /// Default catch-parameter name (Java
    /// `DEFAULT_EXCEPTION_NAME`).
    pub const DEFAULT_EXCEPTION_NAME: &'static str = "_loc_e_";

    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        try_commands: Option<Vec<ItemId>>,
        catch_exception_names: Vec<ItemId>,
        catch_exception_types: Vec<Option<ItemId>>,
        catch_commands: Vec<Vec<ItemId>>,
        finally_commands: Option<Vec<ItemId>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(None, None, NOPRECEDENCE),
            try_commands,
            catch_exception_names,
            catch_exception_types,
            catch_commands,
            finally_commands,
        }
    }
}

impl GraphTargetItem for TryActionItem {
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
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.catch_exception_names {
                visitor.visit(*id);
            }
        }
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in self.catch_exception_types.iter().flatten() {
                visitor.visit(*id);
            }
        }
        if let Some(try_commands) = &self.try_commands
            && let Some(arena) = current_arena()
        {
            let _arena = arena.borrow();
            for id in try_commands {
                visitor.visit(*id);
            }
        }
        for commands in &self.catch_commands {
            if let Some(arena) = current_arena() {
                let _arena = arena.borrow();
                for id in commands {
                    visitor.visit(*id);
                }
            }
        }
        if let Some(finally_commands) = &self.finally_commands
            && let Some(arena) = current_arena()
        {
            let _arena = arena.borrow();
            for id in finally_commands {
                visitor.visit(*id);
            }
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        use std::fmt::Write as _;
        let try_toks: String =
            self.try_commands
                .as_ref()
                .map_or_else(String::new, |try_commands| {
                    crate::graph::graph_target_item::block_tokens_ids(
                        local_data,
                        try_commands,
                        None,
                    )
                    .render_as2()
                });
        let catch_toks: Vec<String> = (0..self.catch_exception_names.len())
            .map(|index| {
                let name_item = &self.catch_exception_names[index];
                let (name_text, name_toks): (String, String) =
                    match crate::graph::item_arena::current_arena() {
                        Some(arena) => {
                            let arena = arena.borrow();
                            let item = arena.get(*name_item);
                            let text = to_string_no_quotes_text(item, local_data);
                            let toks = if text.is_empty() {
                                Self::DEFAULT_EXCEPTION_NAME.to_string()
                            } else if !is_valid_name(&text, &[]) {
                                print_identifier(&text)
                            } else {
                                strip_quotes_tokens(item, local_data).render_as2()
                            };
                            (text, toks)
                        }
                        None => (String::new(), Self::DEFAULT_EXCEPTION_NAME.to_string()),
                    };
                let type_toks: String = match self.catch_exception_types.get(index) {
                    Some(Some(exception_id)) => match crate::graph::item_arena::current_arena() {
                        Some(arena) => {
                            let type_toks_inner = append_no_quotes_tokens(
                                arena.borrow().get(*exception_id),
                                local_data,
                            )
                            .render_as2();
                            format!(":{type_toks_inner}")
                        }
                        None => String::new(),
                    },
                    _ => String::new(),
                };
                let mut owned = local_data.clone();
                if let Some(scope) = &owned.as2_class_member_scope {
                    owned.as2_class_member_scope = Some(scope.with_shadowed_name(&name_text));
                }
                let body_toks: String = if let Some(commands) = self.catch_commands.get(index) {
                    crate::graph::graph_target_item::block_tokens_ids(&owned, commands, None)
                        .render_as2()
                } else {
                    String::new()
                };
                format!("catch({name_toks}{type_toks}) {body_toks}")
            })
            .collect();
        let finally_non_empty = self
            .finally_commands
            .as_ref()
            .is_some_and(|commands| !commands.is_empty());
        let mut out = format!("try{try_toks}");
        for catch_tok in &catch_toks {
            out.push(' ');
            out.push_str(catch_tok);
        }
        if self.catch_exception_names.is_empty() || finally_non_empty {
            let body_toks: String =
                self.finally_commands
                    .as_ref()
                    .map_or_else(String::new, |finally_commands| {
                        crate::graph::graph_target_item::block_tokens_ids(
                            local_data,
                            finally_commands,
                            None,
                        )
                        .render_as2()
                    });
            let _ = write!(out, " finally {body_toks}");
        }
        ItemTokens::literal_as2(&out)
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

impl ActionItem for TryActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for TryActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for TryActionItem {
    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        let mut ret: Vec<Vec<ItemId>> = Vec::new();
        if let Some(try_commands) = &self.try_commands {
            ret.push(clone_list(try_commands));
        }
        for commands in &self.catch_commands {
            ret.push(clone_list(commands));
        }
        if let Some(finally_commands) = &self.finally_commands {
            ret.push(clone_list(finally_commands));
        }
        ret
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        // Java getSubs returns fresh lists for absent
        // bodies; the port exposes only present lists
        // (documented in the port map).
        let mut ret: Vec<&mut Vec<ItemId>> = Vec::new();
        if let Some(try_commands) = &mut self.try_commands {
            ret.push(try_commands);
        }
        for commands in &mut self.catch_commands {
            ret.push(commands);
        }
        if let Some(finally_commands) = &mut self.finally_commands {
            ret.push(finally_commands);
        }
        ret
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        let mut ret: Vec<&Vec<ItemId>> = Vec::new();
        if let Some(try_commands) = &self.try_commands {
            ret.push(try_commands);
        }
        for commands in &self.catch_commands {
            ret.push(commands);
        }
        if let Some(finally_commands) = &self.finally_commands {
            ret.push(finally_commands);
        }
        ret
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        let mut ret: Vec<ContinueItem> = Vec::new();
        if let Some(try_commands) = &self.try_commands {
            ret.extend(collect_continues(try_commands));
        }
        for commands in &self.catch_commands {
            ret.extend(collect_continues(commands));
        }
        if let Some(finally_commands) = &self.finally_commands {
            ret.extend(collect_continues(finally_commands));
        }
        ret
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        let mut ret: Vec<BreakItem> = Vec::new();
        if let Some(try_commands) = &self.try_commands {
            ret.extend(collect_breaks(try_commands));
        }
        for commands in &self.catch_commands {
            ret.extend(collect_breaks(commands));
        }
        if let Some(finally_commands) = &self.finally_commands {
            ret.extend(collect_breaks(finally_commands));
        }
        ret
    }
}
