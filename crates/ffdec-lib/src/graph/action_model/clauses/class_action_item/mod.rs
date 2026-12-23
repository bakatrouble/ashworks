// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.ClassActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations:
//! - Traits are `(key, Option<value>)` pairs (Java
//!   `MyEntry` unported).
//! - `startClass`/`endClass` writer hooks dropped.
//! - Scope installation runs on a cloned `LocalData`.
//! - Uninitialized-var detection runs over the trait
//!   function bodies (Java `detectUninitializedVars`;
//!   `isThis` reads the parser/script
//!   `VariableActionItem`, ported in 6e-76).
//! - `makePrintObfuscated` mutates owned clones of the
//!   implements items (Java mutates in place).

use std::collections::HashSet;

use crate::graph::block::Block;
use crate::graph::graph_target_item::NOPRECEDENCE;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalDataParts;
use crate::graph::simple_value::SimpleValue;

use super::super::action_item::{ActionItem, ActionItemBase, to_string_no_quotes};
use super::super::function_action_item::FunctionActionItem;
use super::class_item_detection::detect_uninitialized_vars;
use crate::graph::item_arena::ItemArena;
use crate::graph::unit_arena::must_rc;

mod tokens;

/// One class trait entry (Java
/// `MyEntry<GraphTargetItem, GraphTargetItem>`).
pub type ClassTraitEntry = (ItemId, Option<ItemId>);

/// Class clause (Java `ClassActionItem`).
#[derive(Debug)]
pub struct ClassActionItem {
    action_item: ActionItemBase,
    /// Extends operand, when present (Java `extendsOp`).
    pub extends_op: Option<ItemId>,
    /// Implements operands (Java `implementsOp`).
    pub implements_op: Vec<ItemId>,
    /// Class name item (Java `className`).
    pub class_name: ItemId,
    /// Trait entries (Java `traits`).
    pub traits: Vec<ClassTraitEntry>,
    /// Static flags per trait (Java `traitsStatic`).
    pub traits_static: Vec<bool>,
    /// Uninitialized variable names (Java
    /// `uninitializedVars`).
    pub uninitialized_vars: HashSet<String>,
}

impl ClassActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            extends_op: self.extends_op.map(|id| arena.copy_subtree(id)),
            implements_op: self
                .implements_op
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            class_name: arena.copy_subtree(self.class_name),
            traits: self.traits.clone(),
            traits_static: self.traits_static.clone(),
            uninitialized_vars: self.uninitialized_vars.clone(),
        }
    }
}

impl ClassActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            extends_op: self.extends_op,
            implements_op: self.implements_op.clone(),
            class_name: self.class_name,
            traits: self.traits.clone(),
            traits_static: self.traits_static.clone(),
            uninitialized_vars: self.uninitialized_vars.clone(),
        }
    }
}

impl ClassActionItem {
    /// Constructs the item (Java constructor, including
    /// uninitialized-var detection).
    #[must_use]
    pub fn new(
        class_name: ItemId,
        extends_op: Option<ItemId>,
        implements_op: Vec<ItemId>,
        traits: Vec<ClassTraitEntry>,
        traits_static: Vec<bool>,
    ) -> Self {
        let empty = LocalDataParts::empty();
        let mut all_usages: Vec<ItemId> = Vec::new();
        for (_, value) in &traits {
            let action_ids: Vec<ItemId> = match (value, current_arena()) {
                (Some(value_id), Some(arena)) => {
                    let arena = arena.borrow();
                    arena
                        .get(*value_id)
                        .as_item::<FunctionActionItem>()
                        .map_or_else(Vec::new, |function| function.actions.clone())
                }
                _ => Vec::new(),
            };
            for id in action_ids {
                if let Some(_arena) = current_arena() {
                    detect_uninitialized_vars(id, &mut all_usages);
                }
            }
        }
        let mut uninitialized_vars: HashSet<String> = all_usages
            .iter()
            .map(|item| to_string_no_quotes(&must_rc(*item), &empty.shared, &empty.state))
            .collect();
        for (key, _) in &traits {
            if let Some(arena) = current_arena() {
                let name = {
                    let arena = arena.borrow();
                    to_string_no_quotes(arena.get(*key), &empty.shared, &empty.state)
                };
                uninitialized_vars.remove(&name);
            }
        }
        Self {
            action_item: ActionItemBase::with_precedence(None, None, NOPRECEDENCE),
            extends_op,
            implements_op,
            class_name,
            traits,
            traits_static,
            uninitialized_vars,
        }
    }
}

impl ActionItem for ClassActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for ClassActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for ClassActionItem {
    fn get_subs(&self) -> Vec<Vec<ItemId>> {
        Vec::new()
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<ItemId>> {
        Vec::new()
    }

    fn get_subs_ref(&self) -> Vec<&Vec<ItemId>> {
        Vec::new()
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        Vec::new()
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        Vec::new()
    }
}
