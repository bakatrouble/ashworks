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

use genco::quote;
use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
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
fn set_type_object(item: &dyn GraphTargetItem) -> Option<Box<dyn GraphTargetItem>> {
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
}

/// For-in clause (Java `ForInActionItem`).
#[derive(Debug)]
pub struct ForInActionItem {
    loop_base: LoopActionItemBase,
    /// Loop variable item (Java `variableName`).
    pub variable_name: Box<dyn GraphTargetItem>,
    /// Enumerated object (Java `enumVariable`).
    pub enum_variable: Box<dyn GraphTargetItem>,
    /// Body commands (Java `commands`).
    pub commands: Vec<Box<dyn GraphTargetItem>>,
    label_used: Cell<bool>,
}

impl Clone for ForInActionItem {
    fn clone(&self) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            variable_name: self.variable_name.clone_box(),
            enum_variable: self.enum_variable.clone_box(),
            commands: self.commands.iter().map(|item| item.clone_box()).collect(),
            label_used: Cell::new(self.label_used.get()),
        }
    }
}

impl ForInActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        loop_ref: LoopRef,
        variable_name: Box<dyn GraphTargetItem>,
        enum_variable: Box<dyn GraphTargetItem>,
        commands: Vec<Box<dyn GraphTargetItem>>,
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

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        self.loop_base.target_base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.loop_base.target_base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.variable_name.as_ref());
        visitor.visit(self.enum_variable.as_ref());
        visitor.visit_all(&self.commands);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let label_toks: Option<genco_lang_as2::Tokens> = if self.label_used.get() {
            let loop_id = self.loop_base.loop_ref.borrow().id;
            Some(quote!($(i32::try_from(loop_id).unwrap_or(i32::MAX).to_string()):))
        } else {
            None
        };
        let var_toks: Option<genco_lang_as2::Tokens> = set_type_object(self.variable_name.as_ref())
            .map(|mut object_item| {
                let is_define_register = self
                    .variable_name
                    .as_any()
                    .downcast_ref::<StoreRegisterActionItem>()
                    .is_some_and(|item| item.define);
                if let Some(variable) = object_item
                    .as_any_mut()
                    .downcast_mut::<GetVariableActionItem>()
                {
                    variable.print_obfuscated_name = true;
                }
                let object_toks = strip_quotes_tokens(object_item.as_ref(), local_data).into_as2();
                if is_define_register {
                    quote!(var $object_toks)
                } else {
                    object_toks
                }
            });
        let enum_toks = self.enum_variable.tokens(local_data).into_as2();
        let enum_toks: genco_lang_as2::Tokens =
            if self.enum_variable.get_precedence() > PRECEDENCE_PRIMARY {
                quote!(($enum_toks))
            } else {
                enum_toks
            };
        let commands_toks: Vec<genco_lang_as2::Tokens> = self
            .commands
            .iter()
            .map(|command| {
                crate::graph::graph_target_item::semicoloned_tokens(command.as_ref(), local_data)
                    .into_as2()
            })
            .collect();
        // Per-command breaks stay explicit: loop iterations
        // share one template row.
        ItemTokens::As2(quote! {
            $label_toks
            for($var_toks in $enum_toks) {
                $(ref toks { toks.indent(); })
                $(for command in &commands_toks => $command $['\r'])
                $(ref toks { toks.unindent(); })
            }
        })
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
    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        vec![self.commands.iter().map(|item| item.clone_box()).collect()]
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>> {
        vec![&mut self.commands]
    }

    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>> {
        vec![&self.commands]
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        collect_continues(&self.commands)
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        collect_breaks(&self.commands)
    }
}
