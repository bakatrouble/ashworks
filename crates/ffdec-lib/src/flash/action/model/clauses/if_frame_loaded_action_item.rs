// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.IfFrameLoadedActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! dropped (no plain-core writer equivalent).

use std::any::Any;
use std::rc::Rc;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{ActionItem, ActionItemBase};

/// If frame loaded (Java `IfFrameLoadedActionItem`).
#[derive(Debug)]
pub struct IfFrameLoadedActionItem {
    action_item: ActionItemBase,
    actions: Vec<Box<dyn GraphTargetItem>>,
    frame: Box<dyn GraphTargetItem>,
}

impl Clone for IfFrameLoadedActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            actions: self.actions.iter().map(|item| item.clone_box()).collect(),
            frame: self.frame.clone_box(),
        }
    }
}

impl IfFrameLoadedActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        frame: Box<dyn GraphTargetItem>,
        actions: Vec<Box<dyn GraphTargetItem>>,
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(instruction, line_start_ins, NOPRECEDENCE),
            actions,
            frame,
        }
    }

    /// Frame operand (Java `getFrame`).
    #[must_use]
    pub fn get_frame(&self) -> &dyn GraphTargetItem {
        self.frame.as_ref()
    }

    /// Body actions (Java `getActions`).
    #[must_use]
    pub fn get_actions(&self) -> &[Box<dyn GraphTargetItem>] {
        &self.actions
    }
}

impl GraphTargetItem for IfFrameLoadedActionItem {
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
        visitor.visit(self.frame.as_ref());
        visitor.visit_all(&self.actions);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let frame_toks = self.frame.tokens(local_data).render_as2();
        let actions_toks = crate::graph::graph::Graph::graph_to_tokens(
            &self
                .actions
                .iter()
                .map(std::convert::AsRef::as_ref)
                .collect::<Vec<_>>(),
            local_data,
        )
        .render_as2();
        ItemTokens::literal_as2(&format!(
            "ifFrameLoaded({frame_toks}) {}",
            crate::graph::item_tokens::braced_text(&actions_toks)
        ))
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

impl ActionItem for IfFrameLoadedActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for IfFrameLoadedActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for IfFrameLoadedActionItem {
    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        vec![self.actions.iter().map(|item| item.clone_box()).collect()]
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>> {
        vec![&mut self.actions]
    }

    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>> {
        vec![&self.actions]
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        collect_continues(&self.actions)
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        collect_breaks(&self.actions)
    }
}
