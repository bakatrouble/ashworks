// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.TellTargetActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! dropped (no plain-core writer equivalent).

use genco::quote;
use std::any::Any;
use std::rc::Rc;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{ActionItem, ActionItemBase};

/// Tell target (Java `TellTargetActionItem`).
#[derive(Debug)]
pub struct TellTargetActionItem {
    action_item: ActionItemBase,
    /// Body items (Java `commands`).
    pub commands: Vec<Box<dyn GraphTargetItem>>,
    /// Target operand (Java `target`).
    pub target: Box<dyn GraphTargetItem>,
    /// Nested form (Java `nested`).
    pub nested: bool,
}

impl Clone for TellTargetActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            commands: self.commands.iter().map(|item| item.clone_box()).collect(),
            target: self.target.clone_box(),
            nested: self.nested,
        }
    }
}

impl TellTargetActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        target: Box<dyn GraphTargetItem>,
        commands: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            commands,
            target,
            nested: false,
        }
    }
}

impl GraphTargetItem for TellTargetActionItem {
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
        visitor.visit(self.target.as_ref());
        visitor.visit_all(&self.commands);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let target_toks = self.target.tokens(local_data).into_as2();
        let commands_toks: Vec<genco_lang_as2::Tokens> = self
            .commands
            .iter()
            .map(|command| {
                crate::graph::graph_target_item::semicoloned_tokens(command.as_ref(), local_data)
                    .into_as2()
            })
            .collect();
        // Per-iteration break: loop iterations share one template row.
        ItemTokens::As2(quote! {
            tellTarget($target_toks)
            {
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

impl ActionItem for TellTargetActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for TellTargetActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for TellTargetActionItem {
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
