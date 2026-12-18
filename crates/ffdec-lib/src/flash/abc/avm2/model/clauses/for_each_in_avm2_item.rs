// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.clauses.ForEachInAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`; the
//! parenthesis-spacing format flag has no plain-core
//! writer hook and defaults Java-false.)

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::helpers::loop_with_type::LOOP_TYPE_LOOP;
use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase, append_block};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::loop_item::{LoopItem, LoopItemBase};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use crate::flash::abc::avm2::model::in_avm2_item::InAvm2Item;

/// for each loop item (Java `ForEachInAVM2Item`).
#[derive(Debug)]
pub struct ForEachInAvm2Item {
    loop_base: LoopItemBase,
    /// Expression (Java `expression`).
    pub expression: Box<InAvm2Item>,
    /// Commands (Java `commands`; nullable in Java).
    pub commands: Option<Vec<Box<dyn GraphTargetItem>>>,
    label_used: Cell<bool>,
}

impl Clone for ForEachInAvm2Item {
    fn clone(&self) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            expression: Box::new((*self.expression).clone()),
            commands: self
                .commands
                .as_ref()
                .map(|items| items.iter().map(|item| item.clone_box()).collect()),
            label_used: Cell::new(self.label_used.get()),
        }
    }
}

impl ForEachInAvm2Item {
    /// Constructs the item (Java constructor; the
    /// commented-out first-command rewrite in Java is
    /// not ported, matching upstream).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        loop_: LoopRef,
        expression: Box<InAvm2Item>,
        commands: Option<Vec<Box<dyn GraphTargetItem>>>,
    ) -> Self {
        Self::new_with_src(
            instruction.map(|ins| ins as Rc<dyn GraphSourceItem>),
            line_start_ins.map(|ins| ins as Rc<dyn GraphSourceItem>),
            loop_,
            expression,
            commands,
        )
    }

    /// Constructs the item from untyped sources (Java
    /// constructor takes `GraphSourceItem`; used when
    /// replacing a `WhileItem`, whose sources are untyped).
    #[must_use]
    pub fn new_with_src(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        loop_: LoopRef,
        expression: Box<InAvm2Item>,
        commands: Option<Vec<Box<dyn GraphTargetItem>>>,
    ) -> Self {
        Self {
            loop_base: LoopItemBase::new(
                Some(Avm2GraphTargetDialect::instance()),
                instruction,
                line_start_ins,
                loop_,
            ),
            expression,
            commands,
            label_used: Cell::new(false),
        }
    }

    /// Shared loop state.
    pub fn loop_base(&self) -> &LoopItemBase {
        &self.loop_base
    }

    /// Whether the loop label was used (Java `labelUsed` flag).
    #[must_use]
    pub fn label_used(&self) -> bool {
        self.label_used.get()
    }
}

impl LoopItem for ForEachInAvm2Item {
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

impl Block for ForEachInAvm2Item {
    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        let mut ret = Vec::new();
        if let Some(commands) = &self.commands {
            ret.push(commands.iter().map(|c| c.clone_box()).collect());
        }
        ret
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>> {
        let mut ret: Vec<&mut Vec<Box<dyn GraphTargetItem>>> = Vec::new();
        if let Some(commands) = &mut self.commands {
            ret.push(commands);
        }
        ret
    }

    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>> {
        let mut ret: Vec<&Vec<Box<dyn GraphTargetItem>>> = Vec::new();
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

impl GraphTargetItem for ForEachInAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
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
        visitor.visit(self.expression.as_ref());
        if let Some(commands) = &self.commands {
            visitor.visit_all(commands);
        }
    }

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.expression.as_ref());
    }

    fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        let loop_id = self.loop_base.loop_id();
        if writer.is_nul_writer() {
            writer.start_loop(loop_id, LOOP_TYPE_LOOP);
        }
        if self.label_used.get() {
            writer.append("loop");
            writer.append_long(loop_id);
            writer.append(":");
            writer.new_line();
        }
        writer.append("for each");
        writer.append("(");
        self.expression.append_to(writer, local_data);
        writer.append(")");
        let commands: &[Box<dyn GraphTargetItem>] = self.commands.as_deref().unwrap_or(&[]);
        append_block(Some(self.expression.as_ref()), writer, local_data, commands);
        if writer.is_nul_writer() {
            let entry = writer.end_loop(loop_id);
            self.label_used.set(entry.used);
        }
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

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        other
            .as_any()
            .downcast_ref::<ForEachInAvm2Item>()
            .is_some_and(|other_item| {
                crate::graph::graph_target_item::objects_value_equals(
                    self.expression.as_ref(),
                    other_item.expression.as_ref(),
                )
            })
    }
}

impl SimpleValue for ForEachInAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}
