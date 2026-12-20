// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.WhileItem`.
//!
//! The `spaceBeforeParenthesesWhileParentheses` formatting check
//! is deferred with `CodeFormatting` (default writer has no
//! formatting config; Java default formatting adds no space
//! there — verified against `CodeFormatting` defaults in its
//! slice).

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::loop_item::{LoopItem, LoopItemBase};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// While statement (Java `WhileItem`).
#[derive(Debug)]
pub struct WhileItem {
    loop_base: LoopItemBase,
    /// Expression (Java `expression`).
    pub expression: Option<Vec<Box<dyn GraphTargetItem>>>,
    /// Commands (Java `commands`).
    pub commands: Option<Vec<Box<dyn GraphTargetItem>>>,
    label_used: Cell<bool>,
}

impl Clone for WhileItem {
    fn clone(&self) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            expression: self
                .expression
                .as_ref()
                .map(|items| items.iter().map(|item| item.clone_box()).collect()),
            commands: self
                .commands
                .as_ref()
                .map(|items| items.iter().map(|item| item.clone_box()).collect()),
            label_used: std::cell::Cell::new(self.label_used.get()),
        }
    }
}

impl WhileItem {
    /// Constructs a while item (Java constructor).
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        loop_: LoopRef,
        expression: Option<Vec<Box<dyn GraphTargetItem>>>,
        commands: Option<Vec<Box<dyn GraphTargetItem>>>,
    ) -> Self {
        Self {
            loop_base: LoopItemBase::new(dialect, src, line_start_ins, loop_),
            expression,
            commands,
            label_used: Cell::new(false),
        }
    }

    /// Shared loop state.
    pub fn loop_base(&self) -> &LoopItemBase {
        &self.loop_base
    }

    /// Whether the loop label was used in the last nul pass.
    pub fn label_used(&self) -> bool {
        self.label_used.get()
    }
}

impl SimpleValue for WhileItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl LoopItem for WhileItem {
    fn loop_ref(&self) -> &LoopRef {
        &self.loop_base.loop_
    }

    fn has_base_body(&self) -> bool {
        true
    }

    fn get_base_body_commands(&self) -> Option<Vec<Box<dyn GraphTargetItem>>> {
        self.commands
            .as_ref()
            .map(|commands| commands.iter().map(|c| c.clone_box()).collect())
    }
}

impl Block for WhileItem {
    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        let mut ret = Vec::new();
        if let Some(expression) = &self.expression {
            ret.push(expression.iter().map(|c| c.clone_box()).collect());
        }
        if let Some(commands) = &self.commands {
            ret.push(commands.iter().map(|c| c.clone_box()).collect());
        }
        ret
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>> {
        let mut ret: Vec<&mut Vec<Box<dyn GraphTargetItem>>> = Vec::new();
        if let Some(expression) = &mut self.expression {
            ret.push(expression);
        }
        if let Some(commands) = &mut self.commands {
            ret.push(commands);
        }
        ret
    }

    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>> {
        let mut ret: Vec<&Vec<Box<dyn GraphTargetItem>>> = Vec::new();
        if let Some(expression) = &self.expression {
            ret.push(expression);
        }
        if let Some(commands) = &self.commands {
            ret.push(commands);
        }
        ret
    }

    fn get_continues(&self) -> Vec<ContinueItem> {
        self.commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_continues(commands))
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        self.commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_breaks(commands))
    }
}

impl GraphTargetItem for WhileItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        self.loop_base.base()
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        self.loop_base.base_mut()
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(expression) = &self.expression {
            visitor.visit_all(expression);
        }
        if let Some(commands) = &self.commands {
            visitor.visit_all(commands);
        }
    }

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(expression) = &self.expression {
            visitor.visit_all(expression);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut acc = ItemTokens::empty(crate::graph::item_tokens::shared_is_as3(
            self.base().dialect.as_deref(),
            local_data,
        ));
        let loop_id = self.loop_base.loop_id();
        if self.label_used.get() {
            acc.push_literal("loop");
            acc.push_literal(&(loop_id).to_string());
            acc.push_literal(":");
            acc.push();
        }
        acc.push_literal("while");
        acc.push_literal("(");
        let mut first = true;
        if let Some(expression) = &self.expression {
            let last = expression.len().saturating_sub(1);
            for (i, item) in expression.iter().enumerate() {
                if item.is_empty() {
                    continue;
                }
                if !first {
                    acc.push_literal(", ");
                }
                first = false;
                if i == last {
                    // Java WhileItem: last.toStringBoolean.
                    acc = acc.concat(item.tokens_bool(local_data));
                } else {
                    acc = acc.concat(item.tokens(local_data));
                }
            }
        }
        acc.push_literal(")");
        // No cloning: Java shares item objects, and nul-pass label
        // state recorded on items must persist to the real pass.
        let commands: &[Box<dyn GraphTargetItem>] = self.commands.as_deref().unwrap_or(&[]);
        let last_expr = self
            .expression
            .as_ref()
            .and_then(|e| e.last())
            .map(std::convert::AsRef::as_ref);
        acc = acc.concat(crate::graph::graph_target_item::block_tokens(
            local_data, commands, last_expr,
        ));
        acc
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
