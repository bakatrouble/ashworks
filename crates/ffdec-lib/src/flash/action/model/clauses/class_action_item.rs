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

use genco::quote;
use std::any::Any;
use std::collections::HashSet;

use crate::graph::block::Block;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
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
pub type ClassTraitEntry = (Box<dyn GraphTargetItem>, Option<Box<dyn GraphTargetItem>>);

/// Class clause (Java `ClassActionItem`).
#[derive(Debug)]
pub struct ClassActionItem {
    action_item: ActionItemBase,
    /// Extends operand, when present (Java `extendsOp`).
    pub extends_op: Option<Box<dyn GraphTargetItem>>,
    /// Implements operands (Java `implementsOp`).
    pub implements_op: Vec<Box<dyn GraphTargetItem>>,
    /// Class name item (Java `className`).
    pub class_name: Box<dyn GraphTargetItem>,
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
            extends_op: self.extends_op.as_ref().map(|item| item.clone_box()),
            implements_op: self
                .implements_op
                .iter()
                .map(|item| item.clone_box())
                .collect(),
            class_name: self.class_name.clone_box(),
            traits: self
                .traits
                .iter()
                .map(|(key, value)| (key.clone_box(), value.as_ref().map(|item| item.clone_box())))
                .collect(),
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
        class_name: Box<dyn GraphTargetItem>,
        extends_op: Option<Box<dyn GraphTargetItem>>,
        implements_op: Vec<Box<dyn GraphTargetItem>>,
        traits: Vec<ClassTraitEntry>,
        traits_static: Vec<bool>,
    ) -> Self {
        let empty = LocalData::empty();
        let mut all_usages: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        for (_, value) in &traits {
            if let Some(function) = value
                .as_ref()
                .and_then(|item| item.as_any().downcast_ref::<FunctionActionItem>())
            {
                for action in &function.actions {
                    detect_uninitialized_vars(action.as_ref(), &mut all_usages);
                }
            }
        }
        let mut uninitialized_vars: HashSet<String> = all_usages
            .iter()
            .map(|item| to_string_no_quotes_text(item.as_ref(), &empty))
            .collect();
        for (key, _) in &traits {
            let name = to_string_no_quotes_text(key.as_ref(), &empty);
            uninitialized_vars.remove(&name);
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
        let name_toks = append_no_quotes_tokens(self.class_name.as_ref(), local_data).into_as2();
        let extends_toks: Option<genco_lang_as2::Tokens> =
            self.extends_op.as_ref().map(|extends_op| {
                let extends_toks_inner =
                    append_no_quotes_tokens(extends_op.as_ref(), local_data).into_as2();
                quote!($[' ']extends $extends_toks_inner)
            });
        let implements_toks: Option<genco_lang_as2::Tokens> = if self.implements_op.is_empty() {
            None
        } else {
            let items_toks: Vec<genco_lang_as2::Tokens> = self
                .implements_op
                .iter()
                .map(|item| {
                    let mut owned = item.clone_box();
                    make_print_obfuscated(owned.as_mut());
                    let stripped = without_global(owned.as_ref());
                    stripped.tokens(local_data).into_as2()
                })
                .collect();
            Some(quote!($[' ']implements $(for item in &items_toks join (, ) => $item)))
        };
        let mut member_toks: Vec<genco_lang_as2::Tokens> = Vec::new();
        for pass in 1..=2 {
            for (index, (key, value)) in self.traits.iter().enumerate() {
                let is_function = value.as_ref().is_some_and(|item| {
                    item.as_any().downcast_ref::<FunctionActionItem>().is_some()
                });
                // Pass 1: variables; pass 2: methods.
                if (pass == 1 && is_function) || (pass == 2 && !is_function) {
                    continue;
                }
                let is_static = self.traits_static.get(index).copied().unwrap_or(false);
                let member_toks_inner: genco_lang_as2::Tokens = if let Some(function_value) = value
                {
                    quote!($(function_value.tokens(local_data).into_as2()))
                } else {
                    let printed =
                        print_identifier(&to_string_no_quotes_text(key.as_ref(), local_data));
                    quote!(var $printed;)
                };
                let member_toks_inner: genco_lang_as2::Tokens = if is_static {
                    quote!(static $member_toks_inner)
                } else {
                    member_toks_inner
                };
                member_toks.push(member_toks_inner);
            }
        }
        for name in &self.uninitialized_vars {
            member_toks.push(quote!(var $name;));
        }
        ItemTokens::As2(quote! {
            class $name_toks$extends_toks$implements_toks {
                $(ref toks { toks.indent(); })
                // Per-member breaks are the join separator:
                // loop iterations share one template row.
                $(for member in &member_toks join ($['\r']) => $member)
                $(ref toks { toks.unindent(); })
            }
        })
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
        visitor.visit(self.class_name.as_ref());
        if let Some(extends_op) = &self.extends_op {
            visitor.visit(extends_op.as_ref());
        }
        visitor.visit_all(&self.implements_op);
        for (key, value) in &self.traits {
            visitor.visit(key.as_ref());
            if let Some(value) = value {
                visitor.visit(value.as_ref());
            }
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut static_members: HashSet<String> = HashSet::new();
        for (index, (key, value)) in self.traits.iter().enumerate() {
            if self.traits_static.get(index).copied().unwrap_or(false) {
                let name = to_string_no_quotes_text(key.as_ref(), local_data);
                static_members.insert(name.clone());
                if let Some(function) = value
                    .as_ref()
                    .and_then(|item| item.as_any().downcast_ref::<FunctionActionItem>())
                    && ((function.is_getter && name.starts_with("__get__"))
                        || (function.is_setter && name.starts_with("__set__")))
                {
                    static_members.insert(name[7..].to_string());
                }
            }
        }
        let mut owned = local_data.clone();
        owned.as2_class_member_scope = Some(As2ClassMemberScope::new(
            self.class_name.as_ref(),
            static_members,
        ));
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
    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        Vec::new()
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>> {
        Vec::new()
    }

    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>> {
        Vec::new()
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        Vec::new()
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        Vec::new()
    }
}
