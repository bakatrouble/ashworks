// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.DeleteActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: name validation uses the
//! documented stand-in; a missing object visits and
//! prints the bare-property branch (Java would NPE in
//! `visit`/`getNeededSources` on a null object).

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
    ActionItem, ActionItemBase, append_no_quotes_tokens, is_valid_name, to_string_no_quotes_text,
};
use super::as2_class_member_scope::As2ClassMemberScope;
use super::direct_value_action_item::DirectValueActionItem;

/// Delete (Java `DeleteActionItem`).
#[derive(Debug)]
pub struct DeleteActionItem {
    action_item: ActionItemBase,
    /// Object operand, when present (Java `object`).
    pub object: Option<Box<dyn GraphTargetItem>>,
    /// Property name item (Java `propertyName`).
    pub property_name: Box<dyn GraphTargetItem>,
    /// Getter-call form (Java `isGetter`).
    pub is_getter: bool,
}

impl Clone for DeleteActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            object: self.object.as_ref().map(|item| item.clone_box()),
            property_name: self.property_name.clone_box(),
            is_getter: self.is_getter,
        }
    }
}

impl DeleteActionItem {
    /// Constructs with an object (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        object: Box<dyn GraphTargetItem>,
        property_name: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self::with_optional_object(instruction, line_start_ins, Some(object), property_name)
    }

    /// Constructs with an optional object (Java null
    /// object form).
    #[must_use]
    pub fn with_optional_object(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        object: Option<Box<dyn GraphTargetItem>>,
        property_name: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            object,
            property_name,
            is_getter: false,
        }
    }
}

impl GraphTargetItem for DeleteActionItem {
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
        if let Some(object) = &self.object {
            visitor.visit(object.as_ref());
        }
        visitor.visit(self.property_name.as_ref());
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
        if let Some(object) = &self.object {
            ret.extend(object.get_needed_sources());
        }
        ret.extend(self.property_name.get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        if let Some(object) = &self.object
            && As2ClassMemberScope::can_shorten(
                object.as_ref(),
                self.property_name.as_ref(),
                local_data,
            )
        {
            let name_toks =
                append_no_quotes_tokens(self.property_name.as_ref(), local_data).into_as2();
            return ItemTokens::As2(quote!(delete $name_toks));
        }
        if let Some(object) = &self.object {
            let object_toks = append_no_quotes_tokens(object.as_ref(), local_data).into_as2();
            let direct_string = self
                .property_name
                .as_any()
                .downcast_ref::<DirectValueActionItem>()
                .is_some_and(super::direct_value_action_item::DirectValueActionItem::is_string);
            let tail: genco_lang_as2::Tokens = if direct_string
                && is_valid_name(
                    &to_string_no_quotes_text(self.property_name.as_ref(), local_data),
                    &[],
                ) {
                let name_toks =
                    append_no_quotes_tokens(self.property_name.as_ref(), local_data).into_as2();
                quote!(.$name_toks)
            } else {
                let name_toks = self.property_name.tokens(local_data).into_as2();
                quote!([$name_toks])
            };
            return ItemTokens::As2(quote!(delete $object_toks$tail));
        }
        let inner: genco_lang_as2::Tokens = if is_valid_name(
            &to_string_no_quotes_text(self.property_name.as_ref(), local_data),
            &[],
        ) {
            append_no_quotes_tokens(self.property_name.as_ref(), local_data).into_as2()
        } else {
            self.property_name.tokens(local_data).into_as2()
        };
        let inner: genco_lang_as2::Tokens =
            if self.property_name.get_precedence() > self.get_precedence() {
                quote!(($inner))
            } else {
                inner
            };
        ItemTokens::As2(quote!(delete $inner))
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
        match other.as_any().downcast_ref::<DeleteActionItem>() {
            Some(other_item) => {
                self.property_name
                    .item_equals(other_item.property_name.as_ref())
                    && match (&self.object, &other_item.object) {
                        (Some(left), Some(right)) => left.item_equals(right.as_ref()),
                        (None, None) => true,
                        _ => false,
                    }
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<DeleteActionItem>() {
            Some(other_item) => {
                objects_value_equals(
                    self.property_name.as_ref(),
                    other_item.property_name.as_ref(),
                ) && match (&self.object, &other_item.object) {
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

impl ActionItem for DeleteActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for DeleteActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
