// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.clauses.TryAVM2Item`
//! (`toSource` has no Java counterpart here. FFDec
//! `ABCException` maps to in-tree
//! `ash_abc_core::structured::Exception`; `NameAVM2Item` catch
//! declarations and `AssignableAVM2Item` catch variables
//! are held as generic item lists until the parser/script
//! slice. The `hilightSpecial` catch wrapping landed
//! in 6e-103 (spans dropped port-wide), so catch names/types print
//! plain.)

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

use super::exception_avm2_item::{exception_type_name, exception_var_name};
use crate::flash::abc::avm2::model::avm2_item::{Avm2Item, Avm2ItemBase};

/// Try item (Java `TryAVM2Item`).
#[derive(Debug)]
pub struct TryAvm2Item {
    avm2: Avm2ItemBase,
    /// Try commands (Java `tryCommands`; nullable).
    pub try_commands: Option<Vec<ItemId>>,
    /// Catch exceptions (Java `catchExceptions`).
    pub catch_exceptions: Vec<ash_abc_core::structured::Exception>,
    /// Catch exceptions 2 (Java `catchExceptions2`;
    /// generic stand-in items).
    pub catch_exceptions2: Vec<ItemId>,
    /// Catch commands (Java `catchCommands`).
    pub catch_commands: Vec<Vec<ItemId>>,
    /// Finally commands (Java `finallyCommands`;
    /// nullable).
    pub finally_commands: Option<Vec<ItemId>>,
    /// Catch variables (Java `catchVariables`;
    /// generic stand-in items).
    pub catch_variables: Vec<Vec<ItemId>>,
    /// Finally catch name (Java `finCatchName`).
    pub fin_catch_name: String,
}

impl TryAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            try_commands: self
                .try_commands
                .as_ref()
                .map(|v| v.iter().map(|id| arena.copy_subtree(*id)).collect()),
            catch_exceptions: self.catch_exceptions.clone(),
            catch_exceptions2: self
                .catch_exceptions2
                .iter()
                .map(|id| arena.copy_subtree(*id))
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
            catch_variables: self
                .catch_variables
                .iter()
                .map(|v| v.iter().map(|id| arena.copy_subtree(*id)).collect())
                .collect(),
            fin_catch_name: self.fin_catch_name.clone(),
        }
    }
}

impl TryAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            try_commands: self.try_commands.clone(),
            catch_exceptions: self.catch_exceptions.clone(),
            catch_exceptions2: self.catch_exceptions2.clone(),
            catch_commands: self.catch_commands.clone(),
            finally_commands: self.finally_commands.clone(),
            catch_variables: self.catch_variables.clone(),
            fin_catch_name: self.fin_catch_name.clone(),
        }
    }
}

impl TryAvm2Item {
    /// Constructs the item (Java constructor, parameter
    /// order preserved; `catch_exceptions2` and
    /// `catch_variables` start empty as in Java).
    #[must_use]
    pub fn new(
        try_commands: Option<Vec<ItemId>>,
        catch_exceptions: Vec<ash_abc_core::structured::Exception>,
        catch_commands: Vec<Vec<ItemId>>,
        finally_commands: Option<Vec<ItemId>>,
        fin_catch_name: String,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(None, None, NOPRECEDENCE),
            try_commands,
            catch_exceptions,
            catch_exceptions2: Vec::new(),
            catch_commands,
            finally_commands,
            catch_variables: Vec::new(),
            fin_catch_name,
        }
    }
}

impl Block for TryAvm2Item {
    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        let mut ret = Vec::new();
        if let Some(try_commands) = &self.try_commands {
            ret.push(try_commands.clone());
        }
        for commands in &self.catch_commands {
            ret.push(commands.clone());
        }
        if let Some(finally_commands) = &self.finally_commands {
            ret.push(finally_commands.clone());
        }
        ret
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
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
        let mut ret = Vec::new();
        if let Some(try_commands) = &self.try_commands {
            ret.extend(collect_continues(try_commands));
        }
        if let Some(finally_commands) = &self.finally_commands {
            ret.extend(collect_continues(finally_commands));
        }
        for commands in &self.catch_commands {
            ret.extend(collect_continues(commands));
        }
        ret
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        let mut ret = Vec::new();
        if let Some(try_commands) = &self.try_commands {
            ret.extend(collect_breaks(try_commands));
        }
        if let Some(finally_commands) = &self.finally_commands {
            ret.extend(collect_breaks(finally_commands));
        }
        for commands in &self.catch_commands {
            ret.extend(collect_breaks(commands));
        }
        ret
    }
}

impl GraphTargetItem for TryAvm2Item {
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
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for declaration in &self.catch_exceptions2 {
                visitor.visit(*declaration);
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
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for variables in &self.catch_variables {
                for variable in variables {
                    visitor.visit(*variable);
                }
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

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for declaration in &self.catch_exceptions2 {
                visitor.visit(*declaration);
            }
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        use std::fmt::Write as _;
        let try_commands: &[ItemId] = self.try_commands.as_deref().unwrap_or(&[]);
        let try_toks =
            crate::graph::graph_target_item::block_tokens_ids(local_data, try_commands, None)
                .render_as3();
        let catch_toks: Vec<String> = self
            .catch_exceptions
            .iter()
            .enumerate()
            .map(|(index, exception)| {
                let mut local_name = exception_var_name(exception, local_data);
                if local_name.is_empty() {
                    local_name.clone_from(&self.fin_catch_name);
                }
                // Java TryAVM2Item (:162-164): hilightSpecial
                // TRY_NAME (with HighlightData) + TRY_TYPE;
                // spans dropped port-wide, text kept (6e-103).
                let empty: &[ItemId] = &[];
                let commands = self.catch_commands.get(index).map_or(empty, Vec::as_slice);
                let body_toks =
                    crate::graph::graph_target_item::block_tokens_ids(local_data, commands, None)
                        .render_as3();
                format!(
                    "catch({local_name}:{}) {body_toks}",
                    exception_type_name(exception, local_data)
                )
            })
            .collect();
        let finally_empty: &[ItemId] = &[];
        let finally_commands = self.finally_commands.as_deref().unwrap_or(finally_empty);
        let mut out = format!("try {try_toks}");
        for catch_tok in &catch_toks {
            out.push(' ');
            out.push_str(catch_tok);
        }
        if self.catch_exceptions.is_empty() || !finally_commands.is_empty() {
            let body_toks = crate::graph::graph_target_item::block_tokens_ids(
                local_data,
                finally_commands,
                None,
            )
            .render_as3();
            let _ = write!(out, " finally {body_toks}");
        }
        ItemTokens::literal_as3(&out)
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
        // Java has no equals override (identity); the
        // port compares the command lists structurally.
        other
            .as_any()
            .downcast_ref::<TryAvm2Item>()
            .is_some_and(|other_item| {
                let mine = self.get_subs();
                let theirs = other_item.get_subs();
                let Some(arena) = current_arena() else {
                    return false;
                };
                let _arena = arena.borrow();
                mine.len() == theirs.len()
                    && mine.iter().zip(theirs.iter()).all(|(a, b)| {
                        a.len() == b.len()
                            && a.iter().zip(b.iter()).all(|(x, y)| {
                                crate::graph::graph_target_item::objects_value_equals(*x, *y)
                            })
                    })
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

impl Avm2Item for TryAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for TryAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
