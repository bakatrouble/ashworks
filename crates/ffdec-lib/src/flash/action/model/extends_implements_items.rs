// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `ExtendsActionItem` and
//! `ImplementsOpActionItem` (`toSource` deferred).
//! The two Java files are kept as separate items here
//! (one module; mapping recorded in the port map).

use genco::quote;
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

use super::action_item::{
    ActionItem, ActionItemBase, items_list_equals, items_list_value_equals, strip_quotes_tokens,
};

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

/// Extends (Java `ExtendsActionItem`).
#[derive(Debug)]
pub struct ExtendsActionItem {
    action_item: ActionItemBase,
    /// Subclass operand (Java `subclass`).
    pub subclass: Box<dyn GraphTargetItem>,
    /// Superclass operand (Java `superclass`).
    pub superclass: Box<dyn GraphTargetItem>,
}

impl Clone for ExtendsActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            subclass: self.subclass.clone_box(),
            superclass: self.superclass.clone_box(),
        }
    }
}

impl ExtendsActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        subclass: Box<dyn GraphTargetItem>,
        superclass: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            subclass,
            superclass,
        }
    }
}

impl GraphTargetItem for ExtendsActionItem {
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
        visitor.visit(self.subclass.as_ref());
        visitor.visit(self.superclass.as_ref());
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        needed(self, &[self.subclass.as_ref(), self.superclass.as_ref()])
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let subclass_toks = self.subclass.tokens(local_data).into_as2();
        let superclass_toks = strip_quotes_tokens(self.superclass.as_ref(), local_data).into_as2();
        ItemTokens::As2(quote!($subclass_toks extends $superclass_toks))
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
        match other.as_any().downcast_ref::<ExtendsActionItem>() {
            Some(other_item) => {
                self.subclass.item_equals(other_item.subclass.as_ref())
                    && self.superclass.item_equals(other_item.superclass.as_ref())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<ExtendsActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.subclass.as_ref(), other_item.subclass.as_ref())
                    && objects_value_equals(
                        self.superclass.as_ref(),
                        other_item.superclass.as_ref(),
                    )
            }
            None => false,
        }
    }
}

impl ActionItem for ExtendsActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for ExtendsActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// Implements (Java `ImplementsOpActionItem`).
#[derive(Debug)]
pub struct ImplementsOpActionItem {
    action_item: ActionItemBase,
    /// Subclass operand (Java `subclass`).
    pub subclass: Box<dyn GraphTargetItem>,
    /// Superclass operands (Java `superclasses`).
    pub superclasses: Vec<Box<dyn GraphTargetItem>>,
}

impl Clone for ImplementsOpActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            subclass: self.subclass.clone_box(),
            superclasses: self
                .superclasses
                .iter()
                .map(|item| item.clone_box())
                .collect(),
        }
    }
}

impl ImplementsOpActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        subclass: Box<dyn GraphTargetItem>,
        superclasses: Vec<Box<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            subclass,
            superclasses,
        }
    }
}

impl GraphTargetItem for ImplementsOpActionItem {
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
        visitor.visit(self.subclass.as_ref());
        for superclass in &self.superclasses {
            visitor.visit(superclass.as_ref());
        }
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret = needed(self, &[self.subclass.as_ref()]);
        for superclass in &self.superclasses {
            ret.extend(superclass.get_needed_sources());
        }
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let subclass_toks = self.subclass.tokens(local_data).into_as2();
        let supers_toks: Vec<genco_lang_as2::Tokens> = self
            .superclasses
            .iter()
            .map(|superclass| superclass.tokens(local_data).into_as2())
            .collect();
        ItemTokens::As2(
            quote!($subclass_toks implements $(for superclass in supers_toks join (,) => $superclass)),
        )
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
        match other.as_any().downcast_ref::<ImplementsOpActionItem>() {
            Some(other_item) => {
                self.subclass.item_equals(other_item.subclass.as_ref())
                    && items_list_equals(&self.superclasses, &other_item.superclasses)
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<ImplementsOpActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.subclass.as_ref(), other_item.subclass.as_ref())
                    && items_list_value_equals(&self.superclasses, &other_item.superclasses)
            }
            None => false,
        }
    }
}

impl ActionItem for ImplementsOpActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for ImplementsOpActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
