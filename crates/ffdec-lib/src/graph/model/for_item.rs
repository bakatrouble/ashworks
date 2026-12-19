// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.ForItem`.
//! Formatting-space check deferred with `CodeFormatting`.

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::flash::helpers::loop_with_type::LOOP_TYPE_LOOP;
use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase, append_block};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::loop_item::{LoopItem, LoopItemBase};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// For loop (Java `ForItem`).
#[derive(Debug)]
pub struct ForItem {
    loop_base: LoopItemBase,
    /// First commands (Java `firstCommands`).
    pub first_commands: Option<Vec<Box<dyn GraphTargetItem>>>,
    /// Expression (Java `expression`).
    pub expression: Box<dyn GraphTargetItem>,
    /// Final commands (Java `finalCommands`).
    pub final_commands: Option<Vec<Box<dyn GraphTargetItem>>>,
    /// Commands (Java `commands`).
    pub commands: Option<Vec<Box<dyn GraphTargetItem>>>,
    label_used: Cell<bool>,
}

impl Clone for ForItem {
    fn clone(&self) -> Self {
        Self {
            loop_base: self.loop_base.clone(),
            first_commands: self
                .first_commands
                .as_ref()
                .map(|items| items.iter().map(|item| item.clone_box()).collect()),
            expression: self.expression.clone_box(),
            final_commands: self
                .final_commands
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

impl ForItem {
    /// Constructs a for item (Java constructor).
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the 8-argument Java ForItem constructor"
    )]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        loop_: LoopRef,
        first_commands: Option<Vec<Box<dyn GraphTargetItem>>>,
        expression: Box<dyn GraphTargetItem>,
        final_commands: Option<Vec<Box<dyn GraphTargetItem>>>,
        commands: Option<Vec<Box<dyn GraphTargetItem>>>,
    ) -> Self {
        Self {
            loop_base: LoopItemBase::new(dialect, src, line_start_ins, loop_),
            first_commands,
            expression,
            final_commands,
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

impl SimpleValue for ForItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl LoopItem for ForItem {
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

impl Block for ForItem {
    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        let mut ret = Vec::new();
        if let Some(first) = &self.first_commands {
            ret.push(first.iter().map(|c| c.clone_box()).collect());
        }
        if let Some(commands) = &self.commands {
            ret.push(commands.iter().map(|c| c.clone_box()).collect());
        }
        if let Some(final_commands) = &self.final_commands {
            ret.push(final_commands.iter().map(|c| c.clone_box()).collect());
        }
        ret
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>> {
        let mut ret: Vec<&mut Vec<Box<dyn GraphTargetItem>>> = Vec::new();
        if let Some(first) = &mut self.first_commands {
            ret.push(first);
        }
        if let Some(commands) = &mut self.commands {
            ret.push(commands);
        }
        if let Some(final_commands) = &mut self.final_commands {
            ret.push(final_commands);
        }
        ret
    }

    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>> {
        let mut ret: Vec<&Vec<Box<dyn GraphTargetItem>>> = Vec::new();
        if let Some(first) = &self.first_commands {
            ret.push(first);
        }
        if let Some(commands) = &self.commands {
            ret.push(commands);
        }
        if let Some(final_commands) = &self.final_commands {
            ret.push(final_commands);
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

impl GraphTargetItem for ForItem {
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
        if let Some(first) = &self.first_commands {
            visitor.visit_all(first);
        }
        visitor.visit(self.expression.as_ref());
        if let Some(commands) = &self.commands {
            visitor.visit_all(commands);
        }
        if let Some(final_commands) = &self.final_commands {
            visitor.visit_all(final_commands);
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
        writer.append("for");
        writer.append("(");
        let mut printed = 0;
        if let Some(first) = &self.first_commands {
            for item in first {
                if item.is_empty() {
                    continue;
                }
                if printed > 0 {
                    writer.append(",");
                }
                item.append_to(writer, local_data);
                printed += 1;
            }
        }
        writer.append("; ");
        // Java ForItem: expression.toStringBoolean.
        self.expression.to_string_boolean(writer, local_data);
        writer.append("; ");
        printed = 0;
        if let Some(final_commands) = &self.final_commands {
            for item in final_commands {
                if item.is_empty() {
                    continue;
                }
                if printed > 0 {
                    writer.append(",");
                }
                item.append_to(writer, local_data);
                printed += 1;
            }
        }
        writer.append(")");
        // No cloning: Java shares item objects, and nul-pass label
        // state recorded on items must persist to the real pass.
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
}
