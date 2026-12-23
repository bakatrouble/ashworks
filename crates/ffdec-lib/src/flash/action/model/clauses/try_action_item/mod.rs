// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.TryActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: writer formatting flags
//! dropped; catch scope shadowing runs on a cloned
//! `LocalData`; absent command lists print no block
//! (Java passes them to `appendBlock`).

mod tokens;

use ash_ast::as2::ast::{Statement as As2Statement, StatementKind as As2StatementKind};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_target_item::NOPRECEDENCE;
use crate::graph::item_arena::ItemId;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::simple_value::SimpleValue;

use super::super::action_item::{ActionItem, ActionItemBase};
use crate::graph::item_arena::ItemArena;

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
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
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
