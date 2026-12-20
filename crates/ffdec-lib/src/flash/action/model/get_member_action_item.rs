// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.GetMemberActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: highlight/wrap hooks on the
//! writer are dropped (no plain-core equivalents);
//! identifier printing/validation use the documented
//! stand-ins in `action_item`.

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
    ActionItem, ActionItemBase, is_valid_name, print_identifier, strip_quotes_tokens,
};
use super::as2_class_member_scope::As2ClassMemberScope;
use super::direct_value_action_item::DirectValueActionItem;

/// Get member (Java `GetMemberActionItem`).
#[derive(Debug)]
pub struct GetMemberActionItem {
    action_item: ActionItemBase,
    /// Object expression (Java `object`).
    pub object: Box<dyn GraphTargetItem>,
    /// Member name item (Java `memberName`).
    pub member_name: Box<dyn GraphTargetItem>,
    /// Print the raw (obfuscated) member name (Java
    /// `printObfuscatedMemberName`).
    pub print_obfuscated_member_name: bool,
    /// Getter-call form (`__get__` in `toSource`) (Java
    /// `isGetter`).
    pub is_getter: bool,
}

impl Clone for GetMemberActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            object: self.object.clone_box(),
            member_name: self.member_name.clone_box(),
            print_obfuscated_member_name: self.print_obfuscated_member_name,
            is_getter: self.is_getter,
        }
    }
}

impl GetMemberActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        object: Box<dyn GraphTargetItem>,
        member_name: Box<dyn GraphTargetItem>,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            object,
            member_name,
            print_obfuscated_member_name: false,
            is_getter: false,
        }
    }
}

impl GraphTargetItem for GetMemberActionItem {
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
        visitor.visit(self.object.as_ref());
        visitor.visit(self.member_name.as_ref());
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
        ret.extend(self.object.get_needed_sources());
        ret.extend(self.member_name.get_needed_sources());
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut out = genco_lang_as2::Tokens::new();
        if As2ClassMemberScope::can_shorten(
            self.object.as_ref(),
            self.member_name.as_ref(),
            local_data,
        ) {
            out.append(strip_quotes_tokens(self.member_name.as_ref(), local_data).into_as2());
            return ItemTokens::As2(out);
        }
        out.append(self.object.tokens(local_data).into_as2());
        let direct = self
            .member_name
            .as_any()
            .downcast_ref::<DirectValueActionItem>();
        if direct.is_some() && self.print_obfuscated_member_name {
            out.append(".");
            let inner = strip_quotes_tokens(self.member_name.as_ref(), local_data).render_as2();
            out.append(print_identifier(&inner));
            return ItemTokens::As2(out);
        }
        let bracket = match direct {
            None => true,
            Some(item) => {
                !item.is_string()
                    || (!self.print_obfuscated_member_name
                        && !is_valid_name(&item.to_string_no_quotes(local_data), &[]))
            }
        };
        if bracket {
            out.append("[");
            out.append(self.member_name.tokens(local_data).into_as2());
            out.append("]");
            return ItemTokens::As2(out);
        }
        out.append(".");
        out.append(strip_quotes_tokens(self.member_name.as_ref(), local_data).into_as2());
        ItemTokens::As2(out)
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
        match other.as_any().downcast_ref::<GetMemberActionItem>() {
            Some(other_item) => {
                self.object.item_equals(other_item.object.as_ref())
                    && self
                        .member_name
                        .item_equals(other_item.member_name.as_ref())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<GetMemberActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.object.as_ref(), other_item.object.as_ref())
                    && objects_value_equals(
                        self.member_name.as_ref(),
                        other_item.member_name.as_ref(),
                    )
            }
            None => false,
        }
    }
}

impl ActionItem for GetMemberActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for GetMemberActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
