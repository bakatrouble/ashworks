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
use super::super::get_member_action_item::GetMemberActionItem;
use super::super::get_variable_action_item::GetVariableActionItem;
use super::super::set_member_action_item::SetMemberActionItem;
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

impl Clone for ClassActionItem {
    fn clone(&self) -> Self {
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

/// Java `isThis` check: a `VariableActionItem` named
/// `this`.
fn is_this(item: &dyn GraphTargetItem) -> bool {
    item.as_any()
        .downcast_ref::<crate::flash::action::parser::script::variable_action_item::VariableActionItem>()
        .is_some_and(|var| var.get_variable_name() == "this")
}

fn detect_uninitialized_vars(item: &dyn GraphTargetItem, ret: &mut Vec<Box<dyn GraphTargetItem>>) {
    if let Some(member) = item.as_any().downcast_ref::<GetMemberActionItem>()
        && is_this(member.object.as_ref())
    {
        ret.push(member.member_name.clone_box());
    }
    if let Some(member) = item.as_any().downcast_ref::<SetMemberActionItem>()
        && is_this(member.object.as_ref())
    {
        ret.push(member.object_name.clone_box());
    }
    for sub in item.get_all_sub_items() {
        detect_uninitialized_vars(sub.as_ref(), ret);
    }
}

#[expect(
    clippy::expect_used,
    reason = "loop condition just checked the same downcast"
)]
fn make_print_obfuscated(item: &mut dyn GraphTargetItem) {
    let mut current: &mut dyn GraphTargetItem = item;
    while current
        .as_any()
        .downcast_ref::<GetMemberActionItem>()
        .is_some()
    {
        let member = current
            .as_any_mut()
            .downcast_mut::<GetMemberActionItem>()
            .expect("checked above");
        member.print_obfuscated_member_name = true;
        current = member.object.as_mut();
    }
    if let Some(variable) = current.as_any_mut().downcast_mut::<GetVariableActionItem>() {
        variable.print_obfuscated_name = true;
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
        let mut all_usages: Vec<Box<dyn GraphTargetItem>> = Vec::new();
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
            .map(|item| to_string_no_quotes_text(item.as_ref(), &empty))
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
                    let mut owned = arena.borrow().get(*id).clone_box();
                    make_print_obfuscated(owned.as_mut());
                    let stripped = without_global(owned.as_ref());
                    stripped.tokens(local_data).render_as2()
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
        if let Some(arena) = current_arena() {
            let arena = arena.borrow();
            visitor.visit(arena.get(self.class_name));
            if let Some(extends_op) = &self.extends_op {
                visitor.visit(arena.get(*extends_op));
            }
        }
        if let Some(arena) = current_arena() {
            let arena = arena.borrow();
            for id in &self.implements_op {
                visitor.visit(arena.get(*id));
            }
        }
        if let Some(arena) = current_arena() {
            let arena = arena.borrow();
            for (key, value) in &self.traits {
                visitor.visit(arena.get(*key));
                if let Some(value_id) = value {
                    visitor.visit(arena.get(*value_id));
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
        owned.as2_class_member_scope = crate::graph::item_arena::current_arena().map(|arena| {
            As2ClassMemberScope::new(arena.borrow().get(self.class_name), static_members)
        });
        self.class_tokens(&owned)
    }

    fn needs_semicolon(&self) -> bool {
        false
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
