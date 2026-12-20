// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.InitObjectActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: identifier printing uses
//! the identity stand-in.

use genco::quote;
use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{
    ActionItem, ActionItemBase, items_list_equals, items_list_value_equals, print_identifier,
    to_string_no_quotes_text,
};
use super::direct_value_action_item::DirectValueActionItem;

/// Init object (Java `InitObjectActionItem`).
#[derive(Debug)]
pub struct InitObjectActionItem {
    action_item: ActionItemBase,
    /// Name items (Java `names`).
    pub names: Vec<Box<dyn GraphTargetItem>>,
    /// Value items (Java `values`).
    pub values: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for InitObjectActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            names: self.names.iter().map(|item| item.clone_box()).collect(),
            values: self.values.iter().map(|item| item.clone_box()).collect(),
        }
    }
}

impl InitObjectActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        names: Vec<Box<dyn GraphTargetItem>>,
        values: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            names,
            values,
        }
    }
}

impl GraphTargetItem for InitObjectActionItem {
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
        visitor.visit_all(&self.names);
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
        for name in &self.names {
            ret.extend(name.get_needed_sources());
        }
        for value in &self.values {
            ret.extend(value.get_needed_sources());
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        // Java iterates values in reverse (stack order).
        let pairs_toks: Vec<genco_lang_as2::Tokens> = (0..self.values.len())
            .rev()
            .map(|index| {
                let name = &self.names[index];
                let simple_direct = name
                    .as_any()
                    .downcast_ref::<DirectValueActionItem>()
                    .is_some_and(crate::graph::simple_value::SimpleValue::is_simple_value);
                let name_toks: genco_lang_as2::Tokens = if simple_direct {
                    let printed =
                        print_identifier(&to_string_no_quotes_text(name.as_ref(), local_data));
                    ItemTokens::literal_as2(&printed).into_as2()
                } else {
                    let name_toks = name.tokens(local_data).into_as2();
                    quote!(($name_toks))
                };
                let value = &self.values[index];
                let value_toks: genco_lang_as2::Tokens =
                    if value.as_any().downcast_ref::<TernarOpItem>().is_some() {
                        let value_toks = value.tokens(local_data).into_as2();
                        quote!(($value_toks))
                    } else {
                        value.tokens(local_data).into_as2()
                    };
                quote!($name_toks:$value_toks)
            })
            .collect();
        ItemTokens::As2(quote!({$(for pair in pairs_toks join (,) => $pair)}))
    }

    fn has_side_effect(&self) -> bool {
        self.names.iter().any(|name| name.has_side_effect())
            || self.values.iter().any(|value| value.has_side_effect())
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
        match other.as_any().downcast_ref::<InitObjectActionItem>() {
            Some(other_item) => {
                items_list_equals(&self.names, &other_item.names)
                    && items_list_equals(&self.values, &other_item.values)
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<InitObjectActionItem>() {
            Some(other_item) => {
                items_list_value_equals(&self.names, &other_item.names)
                    && items_list_value_equals(&self.values, &other_item.values)
            }
            None => false,
        }
    }
}

impl ActionItem for InitObjectActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for InitObjectActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
