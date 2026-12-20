// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.InitArrayActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase, items_list_equals, items_list_value_equals};

/// Init array (Java `InitArrayActionItem`).
#[derive(Debug)]
pub struct InitArrayActionItem {
    action_item: ActionItemBase,
    /// Element items (Java `values`).
    pub values: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for InitArrayActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            values: self.values.iter().map(|item| item.clone_box()).collect(),
        }
    }
}

impl InitArrayActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        values: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            values,
        }
    }
}

impl GraphTargetItem for InitArrayActionItem {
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
        visitor.visit_all(&self.values);
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret: Vec<GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(GraphSourceItemPos::new(src.clone(), self.get_pos()));
        }
        ret.extend(
            self.base()
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos)),
        );
        for value in &self.values {
            ret.extend(value.get_needed_sources());
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as2::Tokens::new();
        out.append("[");
        for (index, value) in self.values.iter().enumerate() {
            if index > 0 {
                out.append(",");
            }
            out.append(value.tokens(local_data).into_as2());
        }
        out.append("]");
        ItemTokens::As2(out)
    }

    fn has_side_effect(&self) -> bool {
        self.values.iter().any(|value| value.has_side_effect())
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
        match other.as_any().downcast_ref::<InitArrayActionItem>() {
            Some(other_item) => items_list_equals(&self.values, &other_item.values),
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<InitArrayActionItem>() {
            Some(other_item) => items_list_value_equals(&self.values, &other_item.values),
            None => false,
        }
    }
}

impl ActionItem for InitArrayActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for InitArrayActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
