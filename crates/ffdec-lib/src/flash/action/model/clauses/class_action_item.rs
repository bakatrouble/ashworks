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

use std::any::Any;
use std::collections::HashSet;

use crate::graph::block::Block;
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
    ActionItem, ActionItemBase, append_no_quotes_tokens, print_identifier, to_string_no_quotes_text,
};
use super::super::as2_class_member_scope::As2ClassMemberScope;
use super::super::function_action_item::FunctionActionItem;
use super::class_helpers::{detect_uninitialized_vars, make_print_obfuscated};
use super::without_global;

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
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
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
        let empty = LocalData::empty();
        let mut all_usages: Vec<crate::graph::item_arena::ItemId> = Vec::new();
        for (_, value) in &traits {
            let action_ids: Vec<ItemId> = match (value, crate::graph::item_arena::current_arena()) {
                (Some(value_id), Some(arena)) => {
                    let arena = arena.borrow();
                    arena
                        .get(*value_id)
                        .as_any()
                        .downcast_ref::<FunctionActionItem>()
                        .map_or_else(Vec::new, |function| function.actions.clone())
                }
                _ => Vec::new(),
            };
            for id in action_ids {
                if let Some(arena) = crate::graph::item_arena::current_arena() {
                    detect_uninitialized_vars(arena.borrow().get(id), &mut all_usages);
                }
            }
        }
        let mut uninitialized_vars: HashSet<String> = all_usages
            .iter()
            .map(|item| {
                to_string_no_quotes_text(&**crate::graph::unit_arena::must_rc(*item), &empty)
            })
            .collect();
        for (key, _) in &traits {
            if let Some(arena) = crate::graph::item_arena::current_arena() {
                let name = {
                    let arena = arena.borrow();
                    to_string_no_quotes_text(arena.get(*key), &empty)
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

    fn class_tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name_toks = match crate::graph::item_arena::current_arena() {
            Some(arena) => append_no_quotes_tokens(arena.borrow().get(self.class_name), local_data)
                .render_as2(),
            None => String::new(),
        };
        let extends_toks: String = self.extends_op.map_or_else(String::new, |extends_id| {
            match crate::graph::item_arena::current_arena() {
                Some(arena) => {
                    let extends_toks_inner =
                        append_no_quotes_tokens(arena.borrow().get(extends_id), local_data)
                            .render_as2();
                    format!(" extends {extends_toks_inner}")
                }
                None => String::new(),
            }
        });
        let implements_toks: String = if self.implements_op.is_empty() {
            String::new()
        } else {
            let items_toks: Vec<String> = self
                .implements_op
                .iter()
                .map(|id| {
                    let Some(arena) = crate::graph::item_arena::current_arena() else {
                        return String::new();
                    };
                    let copy = arena.borrow_mut().copy_subtree(*id);
                    crate::graph::item_arena::with_item_mut(copy, |item| {
                        make_print_obfuscated(item);
                    });
                    let stripped = without_global(copy);
                    crate::graph::unit_arena::must_rc(stripped)
                        .tokens(local_data)
                        .render_as2()
                })
                .collect();
            format!(" implements {}", items_toks.join(", "))
        };
        let mut member_toks: Vec<String> = Vec::new();
        for pass in 1..=2 {
            for (index, (key, value)) in self.traits.iter().enumerate() {
                let is_function = value.is_some_and(|id| {
                    crate::graph::item_arena::current_arena().is_some_and(|arena| {
                        arena
                            .borrow()
                            .get(id)
                            .as_any()
                            .downcast_ref::<FunctionActionItem>()
                            .is_some()
                    })
                });
                // Pass 1: variables; pass 2: methods.
                if (pass == 1 && is_function) || (pass == 2 && !is_function) {
                    continue;
                }
                let is_static = self.traits_static.get(index).copied().unwrap_or(false);
                let member_toks_inner: String =
                    match (value, crate::graph::item_arena::current_arena()) {
                        (Some(value_id), Some(arena)) => arena
                            .borrow()
                            .get(*value_id)
                            .tokens(local_data)
                            .render_as2(),
                        (Some(_), None) => String::new(),
                        (None, _) => {
                            let printed = match crate::graph::item_arena::current_arena() {
                                Some(arena) => print_identifier(&to_string_no_quotes_text(
                                    arena.borrow().get(*key),
                                    local_data,
                                )),
                                None => String::new(),
                            };
                            format!("var {printed};")
                        }
                    };
                let member_toks_inner: String = if is_static {
                    format!("static {member_toks_inner}")
                } else {
                    member_toks_inner
                };
                member_toks.push(member_toks_inner);
            }
        }
        for name in &self.uninitialized_vars {
            member_toks.push(format!("var {name};"));
        }
        ItemTokens::literal_as2(&format!(
            "class {name_toks}{extends_toks}{implements_toks} {}",
            crate::graph::item_tokens::braced_text(&member_toks.join("\n"))
        ))
    }
}

impl GraphTargetItem for ClassActionItem {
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
            visitor.visit(self.class_name);
            if let Some(extends_op) = &self.extends_op {
                visitor.visit(*extends_op);
            }
        }
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.implements_op {
                visitor.visit(*id);
            }
        }
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for (key, value) in &self.traits {
                visitor.visit(*key);
                if let Some(value_id) = value {
                    visitor.visit(*value_id);
                }
            }
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut static_members: HashSet<String> = HashSet::new();
        for (index, (key, value)) in self.traits.iter().enumerate() {
            if self.traits_static.get(index).copied().unwrap_or(false) {
                let Some(arena) = crate::graph::item_arena::current_arena() else {
                    continue;
                };
                let arena = arena.borrow();
                let name = to_string_no_quotes_text(arena.get(*key), local_data);
                static_members.insert(name.clone());
                if let Some(function) =
                    value.and_then(|id| arena.get(id).as_any().downcast_ref::<FunctionActionItem>())
                    && ((function.is_getter && name.starts_with("__get__"))
                        || (function.is_setter && name.starts_with("__set__")))
                {
                    static_members.insert(name[7..].to_string());
                }
            }
        }
        let mut owned = local_data.clone();
        owned.as2_class_member_scope = crate::graph::item_arena::current_arena()
            .map(|_arena| As2ClassMemberScope::new(self.class_name, static_members));
        self.class_tokens(&owned)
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
