// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `FSCommandActionItem` and
//! `FSCommand2ActionItem` (`toSource` deferred).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110).

use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase, items_list_equals, items_list_value_equals};

fn needed(
    item: &dyn GraphTargetItem,
    children: &[&dyn GraphTargetItem],
) -> Vec<GraphSourceItemPos> {
    let mut ret: Vec<GraphSourceItemPos> = Vec::new();
    if let Some(src) = &item.base().src {
        ret.push(GraphSourceItemPos::new(src.clone(), item.get_pos()));
    }
    ret.extend(
        item.base()
            .more_src
            .iter()
            .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos)),
    );
    for child in children {
        ret.extend(child.get_needed_sources());
    }
    ret
}

/// FSCommand (Java `FSCommandActionItem`).
#[derive(Debug)]
pub struct FSCommandActionItem {
    action_item: ActionItemBase,
    /// Command operand (Java `command`).
    pub command: Box<dyn GraphTargetItem>,
    /// Optional parameter operand (Java `parameter`).
    pub parameter: Option<Box<dyn GraphTargetItem>>,
}

impl Clone for FSCommandActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            command: self.command.clone_box(),
            parameter: self.parameter.as_ref().map(|item| item.clone_box()),
        }
    }
}

impl FSCommandActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        command: Box<dyn GraphTargetItem>,
        parameter: Option<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            command,
            parameter,
        }
    }
}

impl GraphTargetItem for FSCommandActionItem {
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
        visitor.visit(self.command.as_ref());
        if let Some(parameter) = &self.parameter {
            visitor.visit(parameter.as_ref());
        }
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        match &self.parameter {
            Some(parameter) => needed(self, &[self.command.as_ref(), parameter.as_ref()]),
            None => needed(self, &[self.command.as_ref()]),
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as2::Tokens::new();
        out.append("fscommand");
        out.append("(");
        out.append(
            self.command
                .tokens_try_with(local_data, "", false)
                .into_as2(),
        );
        if let Some(parameter) = &self.parameter {
            out.append(",");
            out.append(parameter.tokens_try_with(local_data, "", false).into_as2());
        }
        out.append(")");
        ItemTokens::As2(out)
    }

    fn has_side_effect(&self) -> bool {
        true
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
        match other.as_any().downcast_ref::<FSCommandActionItem>() {
            Some(other_item) => {
                self.command.item_equals(other_item.command.as_ref())
                    && match (&self.parameter, &other_item.parameter) {
                        (Some(left), Some(right)) => left.item_equals(right.as_ref()),
                        (None, None) => true,
                        _ => false,
                    }
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<FSCommandActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.command.as_ref(), other_item.command.as_ref())
                    && match (&self.parameter, &other_item.parameter) {
                        (Some(left), Some(right)) => {
                            objects_value_equals(left.as_ref(), right.as_ref())
                        }
                        (None, None) => true,
                        _ => false,
                    }
            }
            None => false,
        }
    }
}

impl ActionItem for FSCommandActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for FSCommandActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// FSCommand2 (Java `FSCommand2ActionItem`).
#[derive(Debug)]
pub struct FSCommand2ActionItem {
    action_item: ActionItemBase,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for FSCommand2ActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            arguments: self.arguments.iter().map(|arg| arg.clone_box()).collect(),
        }
    }
}

impl FSCommand2ActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        arguments: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            arguments,
        }
    }
}

impl GraphTargetItem for FSCommand2ActionItem {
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
        visitor.visit_all(&self.arguments);
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret = needed(self, &[]);
        for arg in &self.arguments {
            ret.extend(arg.get_needed_sources());
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as2::Tokens::new();
        out.append("fscommand2");
        out.append("(");
        for (index, arg) in self.arguments.iter().enumerate() {
            if index > 0 {
                out.append(",");
            }
            out.append(arg.tokens(local_data).into_as2());
        }
        out.append(")");
        ItemTokens::As2(out)
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<FSCommand2ActionItem>() {
            Some(other_item) => items_list_equals(&self.arguments, &other_item.arguments),
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<FSCommand2ActionItem>() {
            Some(other_item) => items_list_value_equals(&self.arguments, &other_item.arguments),
            None => false,
        }
    }
}

impl ActionItem for FSCommand2ActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for FSCommand2ActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
