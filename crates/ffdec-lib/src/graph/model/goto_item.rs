// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.GotoItem`
//! (implements `Block` with direct-children collectors, as in
//! Java).

use std::any::Any;
use std::rc::Rc;

use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::block::{Block, collect_breaks, collect_continues};
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, append_commands,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Goto item (Java `GotoItem`).
#[derive(Debug)]
pub struct GotoItem {
    base: TargetBase,
    /// Label name (Java `labelName`).
    pub label_name: Option<String>,
    /// Target commands (Java `targetCommands`, null until set).
    pub target_commands: Option<Vec<Box<dyn GraphTargetItem>>>,
}

impl Clone for GotoItem {
    fn clone(&self) -> Self {
        Self {
            base: self.base.clone(),
            label_name: self.label_name.clone(),
            target_commands: self
                .target_commands
                .as_ref()
                .map(|commands| commands.iter().map(|item| item.clone_box()).collect()),
        }
    }
}

impl GotoItem {
    /// Constructs a goto item (Java constructor).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        label_name: Option<String>,
    ) -> Self {
        Self {
            base: TargetBase::new(dialect, src, line_start_ins, PRECEDENCE_PRIMARY, None),
            label_name,
            target_commands: None,
        }
    }
}

impl SimpleValue for GotoItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl Block for GotoItem {
    fn get_continues(&self) -> Vec<ContinueItem> {
        // Java: direct children only (no recursion).
        self.target_commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_continues(commands))
    }

    fn get_breaks(&self) -> Vec<BreakItem> {
        self.target_commands
            .as_ref()
            .map_or_else(Vec::new, |commands| collect_breaks(commands))
    }

    fn get_subs(&self) -> Vec<Vec<Box<dyn GraphTargetItem>>> {
        match &self.target_commands {
            Some(commands) => vec![commands.iter().map(|c| c.clone_box()).collect()],
            None => Vec::new(),
        }
    }

    fn get_subs_mut(&mut self) -> Vec<&mut Vec<Box<dyn GraphTargetItem>>> {
        match &mut self.target_commands {
            Some(commands) => vec![commands],
            None => Vec::new(),
        }
    }

    fn get_subs_ref(&self) -> Vec<&Vec<Box<dyn GraphTargetItem>>> {
        match &self.target_commands {
            Some(commands) => vec![commands],
            None => Vec::new(),
        }
    }
}

impl GraphTargetItem for GotoItem {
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
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(commands) = &self.target_commands {
            visitor.visit_all(commands);
        }
    }

    fn visit_children_no_block(&self, _visitor: &mut dyn GraphTargetVisitorInterface) {
        // Java visitNoBlock: empty.
    }

    fn append_to(&self, writer: &mut GraphTextWriter, local_data: &LocalData) {
        if let Some(commands) = &self.target_commands {
            if let Some(label) = &self.label_name {
                writer.append(label);
                writer.append(":");
                writer.new_line();
            }
            append_commands(
                self.base.value.as_deref(),
                writer,
                local_data,
                commands,
                false,
            );
        } else {
            writer.append("\u{00a7}\u{00a7}goto(");
            writer.append(self.label_name.as_deref().unwrap_or(""));
            writer.append(")");
        }
    }

    fn needs_semicolon(&self) -> bool {
        self.target_commands.is_none()
    }

    fn needs_new_line(&self) -> bool {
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
